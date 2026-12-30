#!/usr/bin/env python3
from __future__ import annotations

import argparse
from fractions import Fraction
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import struct
import tempfile
import time
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
REPORT: dict[str, Any] = {"checks": [], "metrics": {}}


def run(command: list[str], *, env: dict[str, str] | None = None) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)


def text(result: subprocess.CompletedProcess[bytes]) -> str:
    return result.stderr.decode("utf-8", "replace")


def ffmpeg(arguments: list[str]) -> subprocess.CompletedProcess[bytes]:
    result = run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", *arguments])
    if result.returncode != 0:
        raise AssertionError(f"ffmpeg failed: {' '.join(arguments)}\n{text(result)}")
    return result


def make_fixture(path: Path, *, audio: bool = True) -> None:
    command = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y",
        "-f", "lavfi", "-i", "testsrc2=size=96x64:rate=12:duration=2",
    ]
    if audio:
        command += ["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=2"]
    command += ["-c:v", "libx264", "-pix_fmt", "yuv420p"]
    if audio:
        command += ["-c:a", "aac", "-shortest"]
    command += [str(path)]
    result = run(command)
    if result.returncode != 0:
        raise AssertionError(text(result))


def make_live_fixture(path: Path) -> None:
    command = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y",
        "-f", "lavfi", "-i", "testsrc2=size=96x64:rate=24:duration=2",
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=2",
        "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-live", "1", str(path),
    ]
    result = run(command)
    if result.returncode != 0:
        raise AssertionError(text(result))
    headers = run(["ffmpeg", "-hide_banner", "-i", str(path)])
    assert "Duration: N/A" in text(headers), text(headers)


def batch(
    binary: Path,
    output: Path,
    source: Path,
    start: str = "0",
    end: str = "1",
    effect: str = "none",
    crop: str = "-",
    mask: str = "-",
    mute: bool = False,
    env: dict[str, str] | None = None,
) -> subprocess.CompletedProcess[bytes]:
    command = [str(binary), "video", str(output), str(source), start, end, effect, crop, mask]
    if mute:
        command.append("mute")
    return run(command, env=env)


def decode_frames(path: Path, *, start: str = "0", end: str = "2", crop: tuple[int, int, int, int] | None = None) -> tuple[int, int, list[bytes]]:
    video_filter = f"trim=start={start}:end={end},setpts=PTS-STARTPTS,format=rgb24"
    width, height = 96, 64
    if crop is not None:
        x, y, crop_width, crop_height = crop
        video_filter += f",crop={crop_width}:{crop_height}:{x}:{y}:exact=1"
        width, height = crop_width, crop_height
    result = ffmpeg(["-i", str(path), "-vf", video_filter, "-f", "rawvideo", "-pix_fmt", "rgb24", "pipe:1"])
    frame_size = width * height * 3
    if not result.stdout or len(result.stdout) % frame_size:
        raise AssertionError(f"invalid decoded frame payload for {path}")
    frames = [result.stdout[offset:offset + frame_size] for offset in range(0, len(result.stdout), frame_size)]
    return width, height, frames


def assert_dominant_color(frame: bytes, color: tuple[int, int, int]) -> None:
    actual = tuple(sum(frame[channel::3]) / (len(frame) // 3) for channel in range(3))
    for observed, expected in zip(actual, color):
        assert abs(observed - expected) <= 2, (actual, color)


def decoded_frame_count(path: Path, *, width: int = 96, height: int = 64) -> int:
    result = ffmpeg(["-i", str(path), "-map", "0:v:0", "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"])
    frame_size = width * height * 3
    if not result.stdout or len(result.stdout) % frame_size:
        raise AssertionError(f"invalid full decode payload for {path}")
    return len(result.stdout) // frame_size


def probe(path: Path) -> tuple[float, bool, str]:
    result = run(["ffmpeg", "-hide_banner", "-i", str(path)])
    output = text(result)
    duration_match = re.search(r"Duration:\s*(\d+):(\d+):(\d+(?:\.\d+)?)", output)
    if not duration_match:
        raise AssertionError(f"missing duration: {output}")
    hours, minutes, seconds = (float(value) for value in duration_match.groups())
    return hours * 3600 + minutes * 60 + seconds, "Audio:" in output, output


def audio_samples(path: Path) -> bytes:
    result = run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-i", str(path), "-map", "0:a:0", "-f", "s16le", "-ac", "1", "-ar", "48000", "pipe:1"])
    if result.returncode != 0:
        raise AssertionError(text(result))
    return result.stdout


def gradient_energy(frame: bytes, width: int, height: int) -> int:
    total = 0
    for y in range(height):
        for x in range(width - 1):
            offset = (y * width + x) * 3
            total += sum(abs(frame[offset + channel] - frame[offset + 3 + channel]) for channel in range(3))
    return total


def mean_error(left: bytes, right: bytes) -> float:
    if len(left) != len(right):
        raise AssertionError("frame size mismatch")
    return sum(abs(a - b) for a, b in zip(left, right)) / len(left)


def expect_error(binary: Path, output: Path, source: Path, needle: str, **kwargs: Any) -> str:
    result = batch(binary, output, source, **kwargs)
    message = text(result)
    assert result.returncode != 0, f"command unexpectedly succeeded: {output}"
    assert needle.lower() in message.lower(), f"missing {needle!r}: {message}"
    assert not output.exists(), f"failed command published {output}"
    assert not list(output.parent.glob(".tmp*")), f"failed command left a temporary output in {output.parent}"
    return message


def check(name: str) -> None:
    REPORT["checks"].append(name)
    print(f"ok {name}")


def assert_empty_range(binary: Path, output: Path, source: Path, start: str, end: str) -> None:
    result = batch(binary, output, source, start, end)
    assert result.returncode != 0, f"frame-free {start}..{end} unexpectedly succeeded: {text(result)}"
    assert not output.exists(), f"frame-free range published {output}"
    assert "frame" in text(result).lower(), text(result)


def assert_one_blue_frame(binary: Path, output: Path, source: Path, reference: list[bytes], *, start: str, end: str) -> None:
    result = batch(binary, output, source, start, end)
    assert result.returncode == 0, text(result)
    frames = decode_frames(output)[2]
    assert len(frames) == 1, (output.name, start, end, len(frames), text(result))
    if output.suffix == ".png":
        assert frames == [reference[1]], (output.name, "PNG pixels differ from blue source frame")
    assert_dominant_color(frames[0], (0, 0, 255))


def verify_half_open_rgb_boundaries(binary: Path, directory: Path) -> None:
    """Compare actual decoded colors against the source's three timestamps."""
    for rate, label, first, stop in (("24", "24", "0.041666666666666664", "0.08333333333333333"),
                                    ("24000/1001", "ntsc", "0.041708333333333334", "0.08341666666666667")):
        source = directory / f"rgb-{label}.mp4"
        ffmpeg(["-f", "lavfi", "-i", f"color=c=red:s=96x64:r={rate},"
                "drawbox=color=blue:t=fill:enable='eq(n,1)',drawbox=color=lime:t=fill:enable='eq(n,2)'",
                "-frames:v", "3", "-pix_fmt", "yuv420p", "-c:v", "libx264", "-n", str(source)])
        reference = decode_frames(source)[2]
        assert len(reference) == 3
        for frame, color in zip(reference, ((255, 0, 0), (0, 0, 255), (0, 255, 0))):
            assert_dominant_color(frame, color)
        check(f"{rate} fps RGB fixture decodes red, blue, green in frame order")
        for extension in ("mp4", "png"):
            output = directory / f"fractional-{label}.{extension}"
            assert_one_blue_frame(binary, output, source, reference, start="0.020", end="0.08333333333333333")
            single = directory / f"single-{label}.{extension}"
            assert_one_blue_frame(binary, single, source, reference, start=first, end=stop)
            check(f"{rate} fps {extension.upper()} selects blue for fractional and frame-aligned cuts")
            if rate == "24":
                # The cut starts just after blue and ends just after green. Both
                # edges would round down to frame timestamps on a 1/12288 clock.
                for limit in ("0.083349", "eof"):
                    target = directory / f"near-tick-{limit}.{extension}"
                    job = batch(binary, target, source, "0.04168", limit)
                    assert job.returncode == 0, text(job)
                    result = decode_frames(target)[2]
                    assert len(result) == 1, (target.name, len(result))
                    assert_dominant_color(result[0], (0, 255, 0))
                assert_empty_range(binary, directory / f"between-{label}.{extension}", source, "0.04168", "0.08332")
                check(f"{extension.upper()} distinguishes cuts on either side of a source time-base tick")
            # The blue frame begins *at* first, so a range ending there is empty.
            for end in ("0.040", first):
                empty = directory / f"empty-{label}-{end}.{extension}"
                assert_empty_range(binary, empty, source, "0.020", end)
        check(f"{rate} fps ranges before or exactly up to blue publish neither PNG nor MP4")


def verify_end_boundary(binary: Path, source: Path, directory: Path) -> None:
    message = expect_error(binary, directory / "past-end.mp4", source, "END", start="0.5", end="3")
    assert "duration" in message.lower(), message
    one = directory / "exact-end.mp4"
    result = batch(binary, one, source, "1.75", "2")
    assert result.returncode == 0 and len(decode_frames(one)[2]) == 3, text(result)
    check("MP4 rejects an out-point beyond EOF but includes all frames up to EOF")


def verify_cover(binary: Path, source: Path, directory: Path) -> None:
    """A JPEG attachment is not a video, whether or not there is a movie track."""
    cover = directory / "cover.jpg"
    ffmpeg(["-f", "lavfi", "-i", "color=blue:size=32x32", "-frames:v", "1", str(cover)])
    for include_video in (False, True):
        media = directory / f"cover-{include_video}.mp4"
        tracks = ["-map", "1:v:0"] if include_video else []
        ffmpeg(["-i", str(cover), "-i", str(source), "-map", "0:v", *tracks, "-map", "1:a:0",
                "-c", "copy", "-disposition:v:0", "attached_pic", str(media)])
        _, _, report = probe(media)
        assert "(attached pic)" in report and report.count("Video:") == 1 + int(include_video), report
        output = media.with_suffix(".png")
        if not include_video:
            expect_error(binary, output, media, "single-file video")
            continue
        result = batch(binary, output, media, start="0.5", end="0.75")
        assert result.returncode == 0 and "96 × 64" in result.stdout.decode(), text(result)
        assert decode_frames(output)[2] == decode_frames(source, start="0.5", end="0.75")[2][:1]
    check("cover-only input rejected and cover plus movie selects the moving picture")


def verify_private_output(binary: Path, source: Path, directory: Path) -> None:
    """Inspect the actual encoder destination, including a forced mid-job failure."""
    if os.name != "posix":
        return
    installed = shutil.which("ffmpeg")
    assert installed
    tools = directory / "test tools"
    tools.mkdir()
    shared = directory / "shared output"
    shared.mkdir()
    shared.chmod(0o1777)
    wrapper = tools / "ffmpeg"
    wrapper.write_text("""#!/bin/sh
for arg in "$@"; do last=$arg; done
case " $* " in
  *' -progress '*)
    case "$last" in /*) path=$last;; *) path=$PWD/$last;; esac
    printf '%s\\n' "$path" > "$STAGE_TRACE"
    mode=$(LC_ALL=C ls -ld "${path%/*}" | cut -c1-10)
    if [ "$mode" != drwx------ ]; then printf 'unexpected directory mode: %s\\n' "$mode" >&2; exit 44; fi
    if [ "$FAIL_RENDER" = 1 ]; then exit 43; fi
    if [ "$FAIL_RENDER" = 2 ]; then printf 'concurrent' > "$LATE_OUTPUT"; fi
    ;;
esac
exec "$ACTUAL_ENCODER" "$@"
""", encoding="utf-8")
    wrapper.chmod(0o700)
    for index, extension in enumerate(("mp4", "png", "mp4")):
        trace = tools / f"stage-{index}"
        target = shared / f"output-{index}.{extension}"
        environment = dict(os.environ, DARKROOM_FFMPEG_DIR=str(tools),
                           ACTUAL_ENCODER=str(Path(installed).resolve()), STAGE_TRACE=str(trace),
                           FAIL_RENDER=str(index), LATE_OUTPUT=str(target))
        result = batch(binary, target, source, env=environment)
        actual = Path(trace.read_text().strip())
        assert actual.parent.parent.resolve() == shared.resolve(), f"not privately staged: {actual}"
        assert not actual.parent.exists(), f"staging left behind: {actual.parent}"
        if index == 0:
            assert result.returncode == 0, text(result)
            assert len(decode_frames(target)[2]) == 12
            target.unlink()
        elif index == 1:
            assert result.returncode != 0 and not target.exists(), text(result)
        else:
            assert result.returncode != 0 and target.read_bytes() == b"concurrent", text(result)
            target.unlink()
        assert not list(shared.iterdir()), list(shared.iterdir())
    check("private encoder staging and cleanup on success, failure and late collision")


def verify_mask_edges(binary: Path, source: Path, directory: Path) -> None:
    """Compare a local edit with the same pixels in a fully processed frame."""
    crop = (1, 3, 63, 47)
    width, height = crop[2:]
    original = decode_frames(source, start="0.5", end="0.75", crop=crop)[2][0]

    def render(effect: str, bounds: str) -> bytes:
        target = directory / f"edge-{effect}-{bounds}.png"
        result = batch(binary, target, source, "0.5", "0.75", effect, "1,3,63,47", bounds)
        assert result.returncode == 0, text(result)
        output = ffmpeg(["-i", str(target), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout
        assert len(output) == width * height * 3
        return output

    for effect in ("negative", "mono", "blur", "denoise-light", "denoise", "denoise-strong"):
        full = render(effect, "-")
        assert full != original
        for x, y, w, h in [(7, 9, 31, 17), (62, 46, 1, 1), (0, 0, width, height)]:
            expected = bytearray(original)
            for row in range(y, y + h):
                start = 3 * (row * width + x)
                expected[start:start + 3 * w] = full[start:start + 3 * w]
            bounds = f"{x},{y},{w},{h}"
            assert render(effect, bounds) == expected, (effect, bounds)
    check("odd mask, last pixel, full coverage and blur context match unmasked frames")


def assert_feathered_pixels(actual: bytes, original: bytes, full: bytes, width: int,
                            bounds: tuple[int, int, int, int], feather: int, label: str) -> bytes:
    """Check every PNG pixel and return an independent integer oracle for lossy video."""
    assert len(actual) == len(original) == len(full), label
    x, y, w, h = bounds
    expected = bytearray(original)
    for row in range(len(actual) // (width * 3)):
        for column in range(width):
            ring = min(column - x, x + w - 1 - column, row - y, y + h - 1 - row)
            offset = 3 * (row * width + column)
            pixel = actual[offset:offset + 3]
            if ring < 0 or ring >= feather:
                reference = original if ring < 0 else full
                expected[offset:offset + 3] = reference[offset:offset + 3]
                assert pixel == reference[offset:offset + 3], (label, column, row)
                continue
            alpha = (255 * (2 * ring + 1) + feather) // (2 * feather)
            for channel, value in enumerate(pixel, offset):
                mix = (255 - alpha) * original[channel] + alpha * full[channel]
                expected[channel] = (mix + 127) // 255
                assert abs(value - expected[channel]) <= 1, (label, column, row, value, expected[channel])
    return bytes(expected)


def verify_feather_masks(binary: Path, source: Path, directory: Path) -> None:
    """Exercise ~N against independently rendered full effects in PNG and MP4."""
    crop = (1, 3, 63, 47)
    width, height = crop[2:]
    stride = width * height * 3
    # Restrict both formats to source frame 3 on the 12 fps fixture.
    start, end = "0.25", repr(4 / 12)
    original = decode_frames(source, start=start, end=end, crop=crop)[2][0]

    def render(name: str, effect: str, mask: str, extension: str = "png", first: str = start, stop: str = end) -> bytes:
        target = directory / f"feather-{name}.{extension}"
        job = batch(binary, target, source, first, stop, effect, "1,3,63,47", mask)
        assert job.returncode == 0, f"{name}: {text(job)}"
        # Do not crop again: the CLI output is already in post-crop coordinates.
        return ffmpeg(["-i", str(target), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout

    cases = [
        ((7, 9, 31, 17), 3),
        ((7, 9, 31, 17), 8),       # exact (min(w,h)-1)//2 limit
        ((0, 0, 17, 13), 2),       # both edges touch the cropped frame
        ((46, 34, 17, 13), 2),     # right/bottom edges touch
        ((62, 46, 1, 1), 0),       # the final pixel has only a hard edge
        ((0, 0, width, height), 4),  # odd full-coverage crop
    ]
    for effect in ("negative", "mono", "blur"):
        full = render(f"{effect}-full", effect, "-")
        assert full != original, effect
        for index, (bounds, feather) in enumerate(cases):
            x, y, w, h = bounds
            mask = f"{x},{y},{w},{h}~{feather}"
            actual = render(f"{effect}-{index}", effect, mask)
            expected = assert_feathered_pixels(actual, original, full, width, bounds, feather, f"{effect} {mask}")
            if feather == 0:
                hard = render(f"{effect}-{index}-hard", effect, mask.split("~")[0])
                assert hard == actual, f"~0 must be byte-identical to a hard edge: {effect}"
            video = render(f"{effect}-{index}-mp4", effect, mask, "mp4")
            assert len(video) == stride, (effect, mask, len(video), stride)
            # MP4 uses the existing lossy H.264 contract; PNG above is the exact oracle.
            assert mean_error(video, expected) < 12, (effect, mask, mean_error(video, expected))
            assert mean_error(video, actual) < 12, (effect, mask, mean_error(video, actual))
        check(f"{effect} ~N PNG band/opaque pixels, odd/touching crops and ~0; MP4 decoded consistency")

    # A feather radius belongs to the rectangle, not its position or interpolation.
    track = "0,0,17,13~2@0.25:1.5:46,34"
    for frame in (1, 6, 15, 21):
        steps = min(15, max(0, frame - 3))
        position = ((2 * 46 * steps + 15) // 30, (2 * 34 * steps + 15) // 30)
        first, stop = repr(frame / 12), repr((frame + 1) / 12)
        frame_original = decode_frames(source, start=first, end=stop, crop=crop)[2][0]
        for effect in ("negative", "mono", "blur"):
            full = render(f"moving-{effect}-{frame}-full", effect, "-", first=first, stop=stop)
            bounds = (*position, 17, 13)
            actual = render(f"moving-{effect}-{frame}", effect, track, first=first, stop=stop)
            assert_feathered_pixels(actual, frame_original, full, width, bounds, 2,
                                    f"moving {effect} frame {frame} at {position}")
    check("moving ~N keeps a fixed radius and independent pixel-centre falloff on every sampled frame")

    for index, mask in enumerate((
        "7,9,31,17~", "7,9,31,17~-1", "7,9,31,17~+1", "7,9,31,17~ 1",
        "7,9,31,17~1.0", "7,9,31,17~9", "7,9,31,17~999999999999999999999",
        "62,46,1,1~1", "7,9,31,17~3=0", "7,9,31,17~٣",
        "7,9,31,17~3@0.25:0.25:1,1", "7,9,31,17@0.25:1.5:1,1~3",
    )):
        expect_error(binary, directory / f"bad-feather-{index}.png", source, "MASK",
                     start="0.25", end="0.5", effect="negative", crop="1,3,63,47", mask=mask)
    check("~N rejects missing/signed/fractional/oversized/non-ASCII radii and misplaced syntax")


def verify_temporal_denoise(binary: Path, directory: Path) -> None:
    """Use exact per-channel samples with known static texture, motion and a scene cut."""
    source = directory / "pulses.mkv"
    # The amplitude stays small within each field. A hard cut and a bright six-pixel
    # moving stripe exercise rejection independently from the noise measurement.
    graph = (r"nullsrc=s=96x64:r=12:d=1.5,format=gbrp,geq="
             r"r=if(lt(N\,10)\,60\,195)+mod(5*X+7*Y+N*7\,17)-8:"
             r"g=if(lt(X\,48)\,200\,40)+mod(3*X+Y+5*N\,17)-8:"
             r"b=if(between(X\,N*5\,N*5+5)\,220\,40)+mod(X+11*Y+6*N\,17)-8")
    ffmpeg(["-f", "lavfi", "-i", graph, "-f", "lavfi", "-i", "sine=f=680:sample_rate=48000:d=1.5",
            "-c:v", "ffv1", "-pix_fmt", "bgr0", "-c:a", "flac", "-live", "1", str(source)])
    assert "Duration: N/A" in text(run(["ffmpeg", "-hide_banner", "-i", str(source)]))
    raw = decode_frames(source)[2]
    assert len(raw) == 18
    preset = "denoise-temporal"

    def frame(name: str, at: str, start: str = "0.25", mask: str = "-") -> bytes:
        out = directory / f"sequence-{name}.png"
        result = run([str(binary), "video", str(out), str(source), at, "1.25", preset, "-", mask, "from:" + start])
        assert result.returncode == 0, text(result)
        return decode_frames(out)[2][0]

    proof = frame("mid", "0.5")
    expected = bytes((sum(values) + 2) // 5 for values in zip(*raw[4:9]))
    # All RGB samples in the rightmost 48 columns have small temporal differences.
    def patch(data: bytes) -> bytes:
        return b"".join(data[(96*y+48)*3:(96*y+96)*3] for y in range(64))

    clean = bytes([60, 40, 40]) * (48 * 64)
    assert patch(proof) == patch(expected)
    before, after = [mean_error(patch(data), clean) for data in (raw[6], proof)]
    assert before > 4 and after < before * 0.5, (before, after)
    REPORT["metrics"]["temporal_rgb_mae"] = [before, after]
    assert proof != frame("boundary", "0.5", "0.5")
    assert min(proof[3*32+2::96*3]) >= 212 and max(proof[3*28+2::96*3]) <= 48
    assert max(frame("pre-cut", "0.75")[0::3]) <= 68
    assert min(frame("post-cut", "0.8333333333333334")[0::3]) >= 187
    check("temporal preview matches five decoded RGB frames, respects a moving edge, hard cut and in point")

    path = "0,0,41,29~6@hold:0:0.5:47,23:1:3,2"
    inside = frame("inside", "0.5", mask=path)
    outside = frame("outside", "0.5", mask="outside:" + path)
    assert_feathered_pixels(inside, raw[6], proof, 96, (47, 23, 41, 29), 6, "temporal inside")
    assert_feathered_pixels(outside, proof, raw[6], 96, (47, 23, 41, 29), 6, "temporal outside")
    check("both sides of a moving feather use the matching source frame after temporal filtering")

    plain, filtered, project, replay = [directory / f"sequence-{name}" for name in
                                         ("base.mp4", "filtered.mp4", "movie.dcut", "replay.mp4")]
    for target in (plain, filtered, project):
        effect = "none" if target == plain else preset + "@0.25=100:1=50"
        result = batch(binary, target, source, "0.25", "eof", effect, "-", "outside:" + path)
        assert result.returncode == 0, text(result)
    saved = run([str(binary), "render", str(replay), str(project)])
    assert saved.returncode == 0, text(saved)
    def timeline(path: Path) -> list[bytes]:
        frames = ffmpeg(["-i", str(path), "-map", "0:v:0", "-fps_mode", "passthrough", "-f", "framemd5", "-"]).stdout
        return [line.split(b",", 4)[2].strip() for line in frames.splitlines() if not line.startswith(b"#")]
    assert timeline(plain) == timeline(filtered) == timeline(replay) == [str(i).encode() for i in range(15)]
    assert audio_samples(plain) == audio_samples(filtered) == audio_samples(replay) != b""
    assert decode_frames(plain)[2] != decode_frames(filtered)[2] == decode_frames(replay)[2]
    check("open-ended temporal cut keeps every frame and audio sample on project replay")


def verify_denoise(binary: Path, directory: Path) -> None:
    """Check spatial noise reduction on three channels, independent of the seek history."""
    source = directory / "grain.mkv"
    # Frame 3 and frame 9 have the same grain, preceded by opposite solid fields.
    base = "nullsrc=s=96x64:r=12:d=1.5,format=gbrp,geq="
    pattern = r"if(eq(mod(N\,6)\,3)\,if(lt(X\,48)\,{}\,{})+mod(X*{}+Y*23\,21)-10\,if(lt(N\,6)\,0\,255))"
    fields = [pattern.format(a, b, m) for a, b, m in [(50, 200, 73), (195, 45, 19), (70, 220, 47)]]
    ffmpeg(["-f", "lavfi", "-i", base + ":".join(f"{key}={value}" for key, value in zip("rgb", fields)),
            "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=1.5",
            "-c:v", "ffv1", "-pix_fmt", "bgr0", "-c:a", "pcm_s16le", str(source)])
    def still(name: str, effect: str, start: str = "0.25", mask: str = "-") -> bytes:
        target = directory / f"grain-{name}.png"
        result = batch(binary, target, source, start, "1.25", effect, "-", mask)
        assert result.returncode == 0, text(result)
        return decode_frames(target)[2][0]

    clean = (bytes([50, 195, 70]) * 48 + bytes([200, 45, 220]) * 48) * 64
    original = still("input", "none")
    assert original == decode_frames(source)[2][3] == decode_frames(source)[2][9]
    assert mean_error(original, clean) > 4
    previous = original
    for preset in ("denoise-light", "denoise", "denoise-strong"):
        proof = still(preset, preset)
        assert proof == still(preset + "-again", preset, "0.75")
        assert max(abs(a - b) for a, b in zip(proof, clean)) <= 11, preset
        for channel in range(3):
            error = mean_error(proof[channel::3], clean[channel::3])
            assert error < mean_error(previous[channel::3], clean[channel::3]), (preset, channel)
        previous = proof
    check("three strengths reduce noise in each RGB channel and keep the edge after a scene cut")

    bounds = (45, 21, 51, 43)
    path = "0,0,51,43~8@hold:0:0.25:45,21:0.75:0,0"
    inside = still("inside", "denoise-strong", mask=path)
    outside = still("outside", "denoise-strong", mask="outside:" + path)
    assert_feathered_pixels(inside, original, previous, 96, bounds, 8, "denoise inside")
    assert_feathered_pixels(outside, previous, original, 96, bounds, 8, "denoise outside")
    check("denoise uses the full neighborhood before applying either side of a moving feather")

    control, result, project = [directory / name for name in ("grain-raw.mp4", "grain-fx.mp4", "grain.dcut")]
    for out in (control, result, project):
        job = batch(binary, out, source, "0.25", "1.25", "none" if out == control else "denoise-strong")
        assert job.returncode == 0, text(job)
    replay = directory / "grain-reopened.mp4"
    opened = run([str(binary), "render", str(replay), str(project)])
    assert opened.returncode == 0, text(opened)
    frames = decode_frames(result)[2]
    assert len(frames) == 12 and frames == decode_frames(replay)[2]
    assert frames != decode_frames(control)[2]
    assert audio_samples(control) == audio_samples(result) == audio_samples(replay) != b""
    assert probe(result)[:2] == (1.0, True)
    check("denoise project reproduces the 12-frame trim and preserves decoded audio samples")

    for index, invalid in enumerate(("denoise:1", "denoise-", "denoise,negate", "denoise=0", "denoise-STRONG")):
        for suffix in ("png", "dcut"):
            expect_error(binary, directory / f"invalid-grain-{index}.{suffix}", source, "EFFECT", effect=invalid)
    check("unrecognized strength and filter expressions leave neither project nor image")


def verify_effect_mix(binary: Path, source: Path, directory: Path) -> None:
    """Check EFFECT @N against original/full-effect pixels, projects and failures."""
    crop = (1, 3, 63, 47)
    width, height = crop[2:]
    stride = width * height * 3
    track = "0,0,17,13~3@0.25:1.5:46,34"
    cases = (
        ("mono", 37),
        ("negative", 0),
        ("blur", 100),
        ("denoise-light", 72),
        ("denoise", 67),
        ("denoise-strong", 83),
    )

    def original(frame: int) -> bytes:
        first, stop = repr(frame / 12), repr((frame + 1) / 12)
        pixels = decode_frames(source, start=first, end=stop, crop=crop)[2][0]
        assert len(pixels) == stride
        return pixels

    def render(name: str, effect: str, mask: str, frame: int) -> bytes:
        target = directory / f"mix-{name}.png"
        first, stop = repr(frame / 12), repr((frame + 1) / 12)
        job = batch(binary, target, source, first, stop, effect, "1,3,63,47", mask)
        assert job.returncode == 0, f"{name}: {text(job)}"
        pixels = ffmpeg(["-i", str(target), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout
        assert len(pixels) == stride, (name, len(pixels), stride)
        return pixels

    def assert_mix(actual: bytes, before: bytes, full: bytes, percent: int, label: str) -> None:
        assert len(actual) == len(before) == len(full) == stride, label
        # The already-feathered control includes the 8-bit alpha. The outer mix
        # uses percentages. Compare in hundredths so either exact half-tie is legal.
        if percent in (0, 100):
            assert actual == (before if percent == 0 else full), (label, percent, "endpoint pixels differ")
        error = max(abs(100 * value - (100 - percent) * a - percent * b)
                    for value, a, b in zip(actual, before, full))
        assert error <= 50, (label, percent, error / 100)

    for effect, percent in cases:
        full_frames = {}
        for frame in (3, 9, 14):
            before = original(frame)
            full = render(f"{effect}-{frame}-full", effect, track, frame)
            actual = render(f"{effect}-{frame}-{percent}", f"{effect}@{percent}", track, frame)
            assert full != before, (effect, frame, "fixture does not exercise the effect")
            assert_mix(actual, before, full, percent, f"{effect} moving mask frame {frame}")
            full_frames[frame] = full
        # @0 is the untouched post-crop frame; @100 and the bare preset are the
        # existing full processed output, including its mask and feather.
        assert render(f"{effect}-zero", f"{effect}@0", track, 9) == original(9)
        assert render(f"{effect}-hundred", f"{effect}@100", track, 9) == full_frames[9]
    check("EFFECT @N mixes original and full moving-feather pixels with exact endpoints and default 100")

    for effect, percent in cases:
        before = original(9)
        mask = "outside:" + track
        full = render(f"{effect}-outside-full", effect, mask, 9)
        actual = render(f"{effect}-outside-{percent}", f"{effect}@{percent}", mask, 9)
        assert full != before, (effect, "outside fixture does not exercise the effect")
        assert_mix(actual, before, full, percent, f"{effect} outside moving feather")
    check("EFFECT @N uses the complete outside-mask feather output as its processed reference")

    effect = "denoise-strong@83"
    direct, project = directory / "mix-direct.mp4", directory / "mix.dcut"
    for output in (direct, project):
        job = batch(binary, output, source, "0.25", "1.25", effect, "1,3,63,47", track)
        assert job.returncode == 0, text(job)
    assert project.read_text(encoding="utf-8").splitlines()[5] == effect
    reopened = directory / "mix-reopened.mp4"
    result = run([str(binary), "render", str(reopened), str(project)])
    assert result.returncode == 0, text(result)
    frames = decode_frames(direct, crop=(0, 0, width, height))[2]
    assert len(frames) == 12 and frames == decode_frames(reopened, crop=(0, 0, width, height))[2]
    audio = audio_samples(direct)
    assert audio and audio == audio_samples(reopened)
    assert probe(direct)[:2] == probe(reopened)[:2] == (1.0, True)
    check("EFFECT @N project keeps its field and reproduces trimmed frames, timing and audio")

    invalid = (
        "mono@", "mono@-1", "mono@+1", "mono@101", "mono@1.0", "mono@ 1", "mono@1 ",
        "mono@1x", "mono@1%", "mono@1:2", "mono@1,2", "mono@@1", "mono@37@1",
        "mono@١", "mono@999999999999999999999", "mono@0x25", "mono@1e1",
    )
    for index, value in enumerate(invalid):
        for suffix in ("png", "dcut"):
            expect_error(binary, directory / f"invalid-mix-{index}.{suffix}", source, "EFFECT", effect=value)
    check("malformed EFFECT @N values publish neither image nor project")


def verify_audio_mix(binary: Path, source: Path, directory: Path) -> None:
    """Measure gain at clip-relative positions without reusing the FFmpeg fade filters."""
    def write(name: str, *flags: str) -> Path:
        path = directory / name
        result = run([str(binary), "video", str(path), str(source), "0.25", "1.75",
                      "mono@0=0:1=100", "-", "0,0,23,19~4@0:1.5:50,40", *flags])
        assert result.returncode == 0, text(result)
        return path

    def video_track(path: Path) -> bytes:
        return ffmpeg(["-i", str(path), "-map", "0:v:0", "-fps_mode", "passthrough",
                       "-f", "framemd5", "-"]).stdout

    flag = "audio:60:500:750"
    normal = write("volume-base.mp4")
    mixed = write("volume-fade.mp4", flag)
    baseline = video_track(normal)
    assert len([line for line in baseline.splitlines() if not line.startswith(b"#")]) == 18
    assert baseline == video_track(mixed)
    assert probe(normal)[:2] == probe(mixed)[:2] == (1.5, True)
    reference = audio_samples(normal)
    samples = audio_samples(mixed)
    assert len(reference) == len(samples) and len(samples) >= 72_000 * 2

    def gain(data: bytes, at: float) -> float:
        start = round((at - 0.02) * 48000) * 2
        def power(pcm: bytes) -> int:
            return sum(s*s for (s,) in struct.iter_unpack("<h", pcm[start:start + 3840]))
        return (power(data) / power(reference)) ** 0.5

    errors = []
    for at in (0.05, 0.125, 0.25, 0.375, 0.6, 0.7, 0.875, 1.125, 1.375, 1.45):
        expected = 0.6 * min(1.0, at / 0.5, (1.5 - at) / 0.75)
        measured = gain(samples, at)
        errors.append(abs(measured - expected))
        assert errors[-1] < 0.025, (at, expected, measured)
    REPORT["metrics"]["sound_max_gain_error"] = max(errors)
    check("nonzero trim: decoded sound follows a 500/750 ms linear envelope without changing frame pixels or PTS")
    hot = write("volume-double.mp4", "audio:200:0:0")
    assert abs(gain(audio_samples(hot), 0.75) - 2.0) < 0.04
    quiet = write("volume-zero.mp4", "audio:0:0:0")
    muted = write("volume-muted.mp4", "mute:60:500:750")
    silent_pcm = audio_samples(quiet)
    assert len(silent_pcm) == len(reference) and not any(silent_pcm)
    assert probe(quiet)[1] and not probe(muted)[1]
    assert video_track(quiet) == video_track(muted) == video_track(hot) == baseline
    check("zero retains a silent audio stream, mute removes it, 200 percent doubles test-tone amplitude")
    project = write("volume.dcut", flag)
    assert project.read_text().splitlines()[8] == flag
    replay = directory / "volume-replayed.mp4"
    result = run([str(binary), "render", str(replay), str(project)])
    assert result.returncode == 0, text(result)
    assert audio_samples(replay) == samples and video_track(replay) == baseline
    check("audio envelope replays the same samples and video alongside mask and strength keys")


def verify_effect_keys(binary: Path, source: Path, directory: Path) -> None:
    """Check absolute-source strength keys against independent none/full controls."""
    crop = (1, 3, 63, 47)
    width, height = crop[2:]
    stride = width * height * 3
    track = "0,0,17,13~3@0.25:1.5:46,34"
    effect = "mono@0.25=0:0.75=100:1.25=0"
    keys = ((Fraction(1, 4), 0), (Fraction(3, 4), 100), (Fraction(5, 4), 0))

    def percent(frame: int) -> Fraction:
        time = Fraction(frame, 12)
        if time <= keys[0][0]:
            return Fraction(keys[0][1])
        for (start, low), (stop, high) in zip(keys, keys[1:]):
            if time <= stop:
                return low + (high - low) * (time - start) / (stop - start)
        return Fraction(keys[-1][1])

    def render(name: str, value: str, frame: int) -> bytes:
        target = directory / f"keys-{name}-{frame}.png"
        job = batch(binary, target, source, repr(frame / 12), repr((frame + 1) / 12),
                    value, "1,3,63,47", track)
        assert job.returncode == 0, f"{name}: {text(job)}"
        pixels = ffmpeg(["-i", str(target), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout
        assert len(pixels) == stride, (name, frame, len(pixels), stride)
        return pixels

    def assert_mix(actual: bytes, before: bytes, full: bytes, amount: Fraction, label: str) -> None:
        if amount == 0:
            assert actual == before, (label, "zero-strength pixels differ from none")
        if amount == 100:
            assert actual == full, (label, "full-strength pixels differ from the preset")
        error = max(abs(100 * value - (100 - amount) * a - amount * b)
                    for value, a, b in zip(actual, before, full))
        assert error <= 100, (label, amount, float(error / 100))

    for frame in (1, 2, 3, 4, 6, 8, 9, 10, 12, 14, 15, 16):
        before = render("none", "none", frame)
        full = render("full", "mono", frame)
        assert full != before, (frame, "fixture does not exercise mono")
        actual = render("track", effect, frame)
        assert_mix(actual, before, full, percent(frame), f"frame {frame}")
    check("EFFECT time keys clamp and interpolate cropped moving-feather PNGs in percentage space")

    def movie(name: str, value: str) -> Path:
        target = directory / f"keys-{name}.mp4"
        job = batch(binary, target, source, "0.5", "1.5", value, "1,3,63,47", track)
        assert job.returncode == 0, f"{name}: {text(job)}"
        return target

    control, full_video, video = movie("none", "none"), movie("full", "mono"), movie("track", effect)
    _, _, before = decode_frames(control, crop=(0, 0, width, height))
    _, _, full = decode_frames(full_video, crop=(0, 0, width, height))
    _, _, actual = decode_frames(video, crop=(0, 0, width, height))
    assert len(before) == len(full) == len(actual) == 12
    assert actual[0] != before[0] and actual[0] != full[0], "mid-strength frame is not a changing mix"
    errors = []
    for index, frame in enumerate(range(6, 18)):
        amount = percent(frame)
        expected = bytes(round(((100 - amount) * a + amount * b) / 100)
                         for a, b in zip(before[index], full[index]))
        error = mean_error(actual[index], expected)
        assert error < 12, (frame, amount, error)
        errors.append(error)
    audio = audio_samples(control)
    assert audio and audio == audio_samples(full_video) == audio_samples(video)
    assert probe(video)[:2] == (1.0, True)
    REPORT["metrics"]["effect_keys_video_max_mean_error"] = max(errors)
    check("EFFECT time keys use absolute source timing for decoded MP4 frames and preserve control audio")


def verify_outside_mask(binary: Path, source: Path, directory: Path) -> None:
    """Check the retained patch at every source frame, not just at the cut or the keys."""
    path = "0,0,33,21~5@hold:0:0.75:63,43:1.25:31,17"
    settings = ("0.25", "1.75", "negative", "-")
    direct, control = directory / "outside.mp4", directory / "inside.mp4"
    project, reopened = directory / "outside.dcut", directory / "outside-reopened.mp4"
    for output in (control, direct, project):
        mask = path if output == control else "outside:" + path
        result = batch(binary, output, source, *settings, mask)
        assert result.returncode == 0, text(result)
    assert "outside:" + path in project.read_text(encoding="utf-8").splitlines()
    result = run([str(binary), "render", str(reopened), str(project)])
    assert result.returncode == 0, text(result)
    _, _, frames = decode_frames(direct)
    assert frames == decode_frames(reopened)[2]
    audio = audio_samples(control)
    assert audio and audio == audio_samples(direct) == audio_samples(reopened)
    assert probe(control)[:2] == probe(direct)[:2] == (1.5, True)
    check("outside project reproduces the edited frames and preserves trim and audio")

    width, _, originals = decode_frames(source, start=settings[0], end=settings[1])
    assert len(frames) == len(originals) == 18
    for frame, (actual, original) in enumerate(zip(frames, originals), 3):
        x, y = (0, 0) if frame < 9 else (63, 43) if frame < 15 else (31, 17)
        proof = directory / f"outside-{frame}.png"
        result = batch(binary, proof, source, repr(frame / 12), repr((frame + 1) / 12),
                       "negative", "-", "outside:" + path)
        assert result.returncode == 0, text(result)
        inverted = bytes(255 - channel for channel in original)
        png = decode_frames(proof)[2][0]
        expected = assert_feathered_pixels(png, inverted, original, width, (x, y, 33, 21), 5, str(frame))
        assert mean_error(actual, expected) < 12, frame
        # A missing patch affects too few pixels to fail a full-frame error bound.
        for row in range(y + 6, y + 15):
            offset = (row * width + x + 6) * 3
            core = slice(offset, offset + 21 * 3)
            assert mean_error(actual[core], original[core]) < mean_error(actual[core], inverted[core]), frame
    check("outside feather retains the moving core on every frame including both hold transitions")

    for index, mask in enumerate(("outside:", "outside:-", "outside:outside:0,0,2,2", "outside:0,0,9,9~5",
                                  "outside:0,0,1,1@0:1:96,0", "0,0,1,1@outside:0:1:1,1")):
        expect_error(binary, directory / f"bad-side-{index}.dcut", source, "MASK", effect="blur", mask=mask)
    check("invalid mask side, width or motion leaves no sidecar")


def verify_moving_mask(binary: Path, source: Path, directory: Path) -> None:
    """Compare a moving patch with original pixels and independent full-frame edits."""
    crop = (1, 3, 63, 47)
    width, height = crop[2:]
    stride = width * height * 3
    original = decode_frames(source, crop=crop)[2]
    assert len(original) == 24
    track = "0,0,17,13@0.25:1.5:46,34"

    def position(frame: int) -> tuple[int, int]:
        # At 12 fps the two anchors fall on frames 3 and 18. Use exact integer
        # arithmetic, independent of the renderer's floating-point time filter.
        steps = min(15, max(0, frame - 3))
        return (2 * 46 * steps + 15) // 30, (2 * 34 * steps + 15) // 30

    def composite(frame: int, full: bytes, x: int, y: int) -> bytes:
        expected = bytearray(original[frame])
        for row in range(y, y + 13):
            offset = 3 * (row * width + x)
            expected[offset:offset + 51] = full[offset:offset + 51]
        assert expected != original[frame] and expected != full
        return bytes(expected)

    def render(name: str, first: int, stop: int, effect: str, mask: str) -> bytes:
        target = directory / name
        job = batch(binary, target, source, repr(first / 12), repr(stop / 12), effect, "1,3,63,47", mask)
        assert job.returncode == 0, text(job)
        # Output is already cropped. Do not apply the input crop a second time.
        return ffmpeg(["-i", str(target), "-fps_mode", "passthrough", "-pix_fmt", "rgb24",
                       "-f", "rawvideo", "pipe:1"]).stdout

    for effect in ("negative", "mono", "blur"):
        for frame in (1, 6, 15, 21):
            key = f"moving-{effect}-{frame}"
            full = render(f"{key}-full.png", frame, frame + 1, effect, "-")
            actual = render(f"{key}.png", frame, frame + 1, effect, track)
            assert len(full) == len(actual) == stride
            assert actual == composite(frame, full, *position(frame)), (effect, frame, position(frame))
    half = render("half.png", 12, 13, "negative", "0,0,17,13@0.5:1.5:1,1")
    inverted = bytes(255 - value for value in original[12])
    assert half == composite(12, inverted, 1, 1), "exact half-pixel ties round up"
    check("moving MASK holds before/after and matches odd, edge-touching PNG blur/mono/negative regions")

    frames = render("moving.mp4", 6, 15, "negative", track)
    assert len(frames) == 9 * stride
    errors = []
    for offset, frame in enumerate(range(6, 15)):
        x, y = position(frame)
        expected = composite(frame, bytes(255 - value for value in original[frame]), x, y)
        actual = frames[offset * stride:(offset + 1) * stride]
        error = mean_error(actual, expected)
        assert error < 12, (frame, (x, y), error)
        assert error < mean_error(actual, original[frame]), (frame, "missing effect")
        errors.append(error)
    REPORT["metrics"]["moving_mask_max_mean_error"] = max(errors)
    check("moving MASK uses original-source times outside a mid-clip MP4 cut on every frame")

    # At 12 fps, the mask turns at frame 12, holds through 15, then reverses.
    legs = "0:1:40,32:1.25:40,32:1.75:8,16"
    for mode, samples in (
        ("", [(3, 10, 8), (12, 40, 32), (18, 24, 24)]),
        ("smooth:", [(3, 6, 5), (12, 40, 32), (17, 32, 28), (18, 24, 24)]),
        ("hold:", [(11, 0, 0), (12, 40, 32), (18, 40, 32), (21, 8, 16)]),
    ):
        mask = f"0,0,17,13@{mode}{legs}"
        for frame, x, y in samples:
            expected = composite(frame, bytes(255 - value for value in original[frame]), x, y)
            actual = render(f"turn-{mode[:-1]}-{frame}.png", frame, frame + 1, "negative", mask)
            assert actual == expected, (mode, frame, x, y)
        check(f"{mode[:-1] or 'linear'} four-key MASK respects source positions and a pause")

    for index, bounds in enumerate((
        "0,0,17,13@0.5:0.5:46,34",
        "0,0,17,13@1.5:0.25:46,34",
        "0,0,17,13@-0.1:1.5:46,34",
        "0,0,17,13@0.25:1e0:46,34",
        "0,0,17,13@0.25:1.5:-1,34",
        "0,0,17,13@0.25:1.5:46",
        "0,0,17,13@0.25:1.5:46,34:1",
        "0,0,17,13@0.25:1.5:46+1,34",
        "0,0,17,13@0.25:1.5:47,34",
        "0,0,17,13@hold:0:1:1,2:1:2,3",
        "0,0,17,13@smooth:0:1:47,34:2:1,2",
        "0,0,17,13@0" + "".join(f":{n}:0,0" for n in range(1, 17)),
    )):
        expect_error(binary, directory / f"bad-moving-{index}.png", source, "MASK",
                     start="0.5", end="0.75", effect="negative", crop="1,3,63,47", mask=bounds)
    check("moving MASK rejects equal/reversed/invalid times, expressions and out-of-bounds keyframes")


def verify_project(binary: Path, source: Path, directory: Path) -> None:
    """Check a relocated edit against direct output including trim, playback position and audio."""
    folder = directory / "剪辑 01"
    folder.mkdir()
    video = folder / "原片.mp4"
    shutil.copyfile(source, video)
    project = folder / "turn.dcut"
    settings = ("0.25", "1.75", "negative", "2,4,80,52", "0,0,16,12@smooth:0:0.75:60,34:1.5:32,20")
    result = batch(binary, project, video, *settings)
    assert result.returncode == 0, text(result)
    original = project.read_bytes()
    assert original.decode().splitlines()[:2] == ["DARKROOM-CUT 1", video.name]
    assert str(directory).encode() not in original and len(original) <= 16384
    assert batch(binary, project, video, *settings, mute=True).returncode != 0
    assert project.read_bytes() == original
    check("a sibling project stores no absolute path and cannot overwrite an earlier edit")

    moved = folder.rename(directory / "剪辑 02")
    project = moved / project.name
    video = moved / video.name
    reopened = run([str(binary), "--headless", "--software", "--open", str(project)])
    assert reopened.returncode == 0, text(reopened)
    for ext in ("mp4", "png"):
        direct = directory / f"straight.{ext}"
        saved = directory / f"saved.{ext}"
        result = batch(binary, direct, video, *settings)
        assert result.returncode == 0, text(result)
        command = [str(binary), "render", str(saved), str(project)]
        result = run(command)
        assert result.returncode == 0, text(result)
        reference = decode_frames(direct, crop=(0, 0, 80, 52))[2]
        assert len(reference) == (18 if ext == "mp4" else 1)
        assert reference == decode_frames(saved, crop=(0, 0, 80, 52))[2]
        if ext == "mp4":
            samples = audio_samples(saved)
            assert samples and samples == audio_samples(direct)
        published = saved.read_bytes()
        assert run(command).returncode != 0 and saved.read_bytes() == published
    check("moved project reopens and reproduces all 18 cropped frames, audio and a still")

    silent = moved / "silent.dcut"
    muted = directory / "replayed-silent.mp4"
    result = batch(binary, silent, video, *settings, mute=True)
    assert result.returncode == 0, text(result)
    result = run([str(binary), "render", str(muted), str(silent)])
    assert result.returncode == 0 and not probe(muted)[1], text(result)
    assert video.read_bytes() == source.read_bytes() and project.read_bytes() == original
    check("a muted copy renders without audio and leaves both the video and original project unchanged")

    rejected = directory / "rejected.png"
    command = [str(binary), "render", str(rejected), str(project)]
    video.rename(moved / "elsewhere.mp4")
    assert run(command).returncode != 0 and not rejected.exists()
    (moved / "elsewhere.mp4").rename(video)
    project.write_bytes(original.replace(b"CUT 1", b"CUT 2", 1))
    assert run(command).returncode != 0 and not rejected.exists()
    check("missing source and unsupported project version publish no output")


def verify_eof(binary: Path, source: Path, directory: Path) -> None:
    live = directory / "live.mkv"
    make_live_fixture(live)
    assert decoded_frame_count(live) == 48
    check("live Matroska fixture reports Duration: N/A and decodes 48 frames")

    installed = shutil.which("ffmpeg")
    assert installed
    tools = directory / "eof tools"
    tools.mkdir()
    trace = directory / "eof-render.args"
    wrapper = tools / "ffmpeg"
    wrapper.write_text("""#!/bin/sh
case " $* " in
  *' -progress '*) printf '%s\\n' "$@" > "$RENDER_TRACE";;
esac
exec "$ACTUAL_ENCODER" "$@"
""", encoding="utf-8")
    wrapper.chmod(0o700)
    environment = dict(os.environ, DARKROOM_FFMPEG_DIR=str(tools),
                       ACTUAL_ENCODER=str(Path(installed).resolve()), RENDER_TRACE=str(trace))

    eof = directory / "eof.mp4"
    result = batch(binary, eof, live, "0", "eof", env=environment)
    assert result.returncode == 0, text(result)
    assert decoded_frame_count(eof) == 48
    assert audio_samples(eof)
    arguments = trace.read_text(encoding="utf-8").splitlines()
    assert "-ss" in arguments and arguments[arguments.index("-ss") + 1] == "0", arguments
    assert "-t" not in arguments, arguments
    check("MP4 END=eof omits -t, keeps -ss and decodes all 48 frames")

    manual = directory / "manual.mp4"
    result = batch(binary, manual, live, "0", "1")
    assert result.returncode == 0, text(result)
    assert decoded_frame_count(manual) == 24
    nonzero = directory / "nonzero-eof.mp4"
    result = batch(binary, nonzero, live, "0.5", "eof", env=environment)
    assert result.returncode == 0, text(result)
    assert decoded_frame_count(nonzero) == 36
    arguments = trace.read_text(encoding="utf-8").splitlines()
    assert arguments[arguments.index("-ss") + 1] == "0.5" and "-t" not in arguments, arguments
    _, _, source_frames = decode_frames(live)
    _, _, nonzero_frames = decode_frames(nonzero)
    assert len(nonzero_frames) == 36
    assert mean_error(nonzero_frames[0], source_frames[12]) < 12
    assert mean_error(nonzero_frames[-1], source_frames[-1]) < 12
    check("finite 1s END and nonzero START retain exact decoded frame counts")

    still = directory / "eof.png"
    result = batch(binary, still, live, "1.5", "eof", env=environment)
    assert result.returncode == 0, text(result)
    assert decoded_frame_count(still) == 1
    assert decode_frames(still)[2] == [source_frames[36]]
    arguments = trace.read_text(encoding="utf-8").splitlines()
    assert arguments[arguments.index("-ss") + 1] == "1.5", arguments
    assert "-t" not in arguments and arguments[arguments.index("-frames:v") + 1] == "1", arguments
    check("PNG END=eof emits exactly one frame at START")

    known = directory / "known-eof.mp4"
    result = batch(binary, known, source, "0", "eof")
    assert result.returncode == 0, text(result)
    assert decoded_frame_count(known) == 24
    expect_error(binary, directory / "known-at-end.mp4", source, "frame", start="2", end="eof")
    expect_error(binary, directory / "live-at-end.mp4", live, "frame", start="2", end="eof")
    expect_error(binary, directory / "live-past-end.mp4", live, "frame", start="3", end="eof")
    expect_error(binary, directory / "known-past-end.mp4", source, "END", start="0", end="3")
    check("known- and unknown-duration END=eof validate START and numeric END still rejects overflow")

    for index, end in enumerate(("", "EOF", " eof", "eof ", "NaN", "inf", "-1", "1e0")):
        expect_error(binary, directory / f"bad-eof-{index}.mp4", live, "finite", start="0", end=end)
    expect_error(binary, directory / "eof-start.mp4", live, "finite", start="eof", end="1")
    check("only exact lowercase eof is accepted as END")

    original = eof.read_bytes()
    result = batch(binary, eof, live, "0", "eof")
    assert result.returncode != 0 and eof.read_bytes() == original
    check("END=eof never clobbers an existing output")


def verify(binary: Path, directory: Path) -> None:
    source = directory / "source.mp4"
    silent = directory / "silent.mp4"
    make_fixture(source)
    make_fixture(silent, audio=False)
    check("lavfi fixtures")
    verify_feather_masks(binary, source, directory)
    verify_outside_mask(binary, source, directory)
    verify_denoise(binary, directory)
    verify_temporal_denoise(binary, directory)
    verify_effect_mix(binary, source, directory)
    verify_effect_keys(binary, source, directory)
    verify_audio_mix(binary, source, directory)
    verify_moving_mask(binary, source, directory)
    verify_project(binary, source, directory)
    verify_half_open_rgb_boundaries(binary, directory)
    verify_eof(binary, source, directory)
    verify_cover(binary, source, directory)
    verify_end_boundary(binary, source, directory)
    for clip, sound in [(source, "audio"), (silent, "silent")]:
        result = run([str(binary), "--headless", "--software", "--open", str(clip)])
        assert result.returncode == 0, text(result)
        startup = result.stdout.decode("utf-8")
        assert f"video 96 × 64 · 2.000 s · 12 fps · {sound}" in startup, startup
        assert "rendered bytes" in startup, startup
    check("desktop video startup, full duration, dimensions, frame rate and audio")

    width, height, source_frames = decode_frames(source, start="0.5", end="0.75")
    assert (width, height) == (96, 64) and source_frames
    source_frame = source_frames[0]

    # The display matrix changes both the dimensions and the crop coordinate space.
    portrait = directory / "portrait.mp4"
    ffmpeg(["-display_rotation:v:0", "90", "-i", str(source), "-c", "copy", str(portrait)])
    result = run([str(binary), "--headless", "--software", "--open", str(portrait)])
    assert result.returncode == 0 and "video 64 × 96" in result.stdout.decode(), text(result)
    strip = directory / "portrait.png"
    result = batch(binary, strip, portrait, "0.5", "0.75", "none", "0,88,64,8")
    assert result.returncode == 0, text(result)
    pixels = ffmpeg(["-i", str(strip), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout
    expected_strip = bytearray()
    for y in range(88, 96):
        for x in range(64):
            offset = (x * 96 + 95 - y) * 3
            expected_strip.extend(source_frame[offset:offset + 3])
    assert pixels == expected_strip
    expect_error(binary, directory / "outside-portrait.png", portrait, "CROP", crop="64,0,1,1")
    check("portrait rotation, pixel mapping and display-space crop bounds")

    # A second, rotated camera angle must not change geometry of the selected first stream.
    dual = directory / "two-angles.mp4"
    ffmpeg(["-i", str(source), "-i", str(portrait), "-map", "0:v:0", "-map", "1:v:0",
            "-c", "copy", str(dual)])
    headers = probe(dual)[2]
    assert headers.count("Video:") == 2 and "rotation of 90" in headers, headers
    primary = directory / "primary-edge.png"
    result = batch(binary, primary, dual, "0.5", "0.75", "none", "88,0,8,64")
    assert result.returncode == 0, text(result)
    strip_bytes = ffmpeg(["-i", str(primary), "-pix_fmt", "rgb24", "-f", "rawvideo", "pipe:1"]).stdout
    assert strip_bytes == b"".join(source_frame[(y * 96 + 88) * 3:(y + 1) * 96 * 3] for y in range(64))
    check("secondary display matrix does not rotate the primary stream")

    named = directory / "named.mp4"
    ffmpeg(["-i", str(source), "-map", "0:v:0", "-metadata:s:v:0",
            "handler_name=rotation of 90.00 degrees", "-c", "copy", str(named)])
    assert "rotation of 90.00 degrees" in probe(named)[2]
    result = run([str(binary), "--headless", "--software", "--open", str(named)])
    assert result.returncode == 0 and "video 96 × 64" in result.stdout.decode(), result.stdout
    check("metadata captions are not display matrices")

    identity = directory / "identity.png"
    result = batch(binary, identity, source, "0.5", "0.75")
    assert result.returncode == 0, text(result)
    width, height, frames = decode_frames(identity)
    assert (width, height, len(frames)) == (96, 64, 1)
    assert frames[0] == source_frame
    check("png identity preview pixels")

    negative = directory / "negative.png"
    result = batch(binary, negative, source, "0.5", "0.75", "negative")
    assert result.returncode == 0, text(result)
    _, _, frames = decode_frames(negative)
    assert frames[0] == bytes(255 - value for value in source_frame)
    check("png negative preview pixels")

    mono = directory / "mono.png"
    result = batch(binary, mono, source, "0.5", "0.75", "mono")
    assert result.returncode == 0, text(result)
    _, _, frames = decode_frames(mono)
    assert max(abs(frames[0][offset] - frames[0][offset + 1]) for offset in range(0, len(frames[0]), 3)) <= 1
    assert max(abs(frames[0][offset + 1] - frames[0][offset + 2]) for offset in range(0, len(frames[0]), 3)) <= 1
    assert frames[0] != source_frame
    check("png mono preview channels")

    blur = directory / "blur.png"
    result = batch(binary, blur, source, "0.5", "0.75", "blur")
    assert result.returncode == 0, text(result)
    _, _, frames = decode_frames(blur)
    blur_energy = gradient_energy(frames[0], 96, 64)
    source_energy = gradient_energy(source_frame, 96, 64)
    assert blur_energy < source_energy * 0.8, (blur_energy, source_energy)
    REPORT["metrics"]["blur_gradient_ratio"] = blur_energy / source_energy
    check("png blur reduces gradient energy")

    crop = (8, 8, 64, 48)
    mask = (16, 12, 16, 16)
    masked = directory / "masked.png"
    result = batch(binary, masked, source, "0.5", "0.75", "negative", "8,8,64,48", "16,12,16,16")
    assert result.returncode == 0, text(result)
    width, height, frames = decode_frames(masked, crop=crop)
    assert (width, height, len(frames)) == (64, 48, 1)
    _, _, cropped_frames = decode_frames(source, start="0.5", end="0.75", crop=crop)
    cropped = cropped_frames[0]
    mask_x, mask_y, mask_width, mask_height = mask
    for y in range(height):
        for x in range(width):
            offset = (y * width + x) * 3
            expected = cropped[offset:offset + 3]
            if mask_x <= x < mask_x + mask_width and mask_y <= y < mask_y + mask_height:
                expected = bytes(255 - value for value in expected)
            assert frames[0][offset:offset + 3] == expected, (x, y)
    check("png crop and post-crop mask pixels")
    verify_mask_edges(binary, source, directory)

    odd = directory / "odd.mp4"
    result = batch(binary, odd, source, "0.25", "0.75", "negative", "1,1,63,47")
    assert result.returncode == 0, text(result)
    width, height, odd_frames = decode_frames(odd, start="0", end="3", crop=(1, 1, 63, 47))
    assert (width, height) == (63, 47) and odd_frames
    check("mp4 preserves odd integer crop dimensions")

    video = directory / "trimmed.mp4"
    result = batch(binary, video, source, "0.5", "1.25", "negative", "8,8,64,48", "16,12,16,16")
    assert result.returncode == 0, text(result)
    duration, has_audio, _ = probe(video)
    assert abs(duration - 0.75) <= 1 / 12 + 0.01, duration
    assert has_audio
    assert audio_samples(video)
    width, height, video_frames = decode_frames(video, start="0", end="3", crop=crop)
    assert (width, height) == (64, 48)
    assert 8 <= len(video_frames) <= 10, len(video_frames)
    _, _, reference_frames = decode_frames(source, start="0.5", end="1.25", crop=crop)
    errors = []
    for actual, reference in zip(video_frames, reference_frames):
        expected = bytearray(reference)
        for y in range(height):
            for x in range(width):
                if mask_x <= x < mask_x + mask_width and mask_y <= y < mask_y + mask_height:
                    offset = (y * width + x) * 3
                    expected[offset:offset + 3] = bytes(255 - value for value in reference[offset:offset + 3])
        errors.append(mean_error(actual, bytes(expected)))
    assert errors and max(errors) < 12, errors
    _, _, preview_frames = decode_frames(masked, crop=crop)
    assert mean_error(video_frames[0], preview_frames[0]) < 12
    REPORT["metrics"].update({"video_duration": duration, "video_frames": len(video_frames), "video_max_mean_error": max(errors)})
    check("mp4 trim duration audio and decoded pixels")

    # A playhead in/out mark on the same nominal frame must keep that frame and no neighbor.
    references = decode_frames(silent)[2]
    assert len(references) == 24
    for i in (0, 7, 23):
        frame = directory / f"single-{i}.mp4"
        result = batch(binary, frame, silent, str(i / 12), str((i + 1) / 12))
        assert result.returncode == 0 and b"1 frame(s)" in result.stdout, text(result)
        decoded = decode_frames(frame)[2]
        assert len(decoded) == 1 and mean_error(decoded[0], references[i]) < 12, i
        still = directory / f"single-{i}.png"
        result = batch(binary, still, silent, str(i / 12), str((i + 1) / 12))
        assert result.returncode == 0, text(result)
        assert decode_frames(still)[2] == [references[i]], i
    check("first, interior and final single-frame intervals match preview and export")

    delayed = directory / "delayed.mkv"
    ffmpeg(["-i", str(silent), "-itsoffset", "0.5", "-f", "lavfi", "-i",
            "sine=frequency=730:sample_rate=48000:duration=1", "-c:v", "copy", "-c:a", "pcm_s16le", str(delayed)])
    synced = directory / "offset.mp4"
    result = batch(binary, synced, delayed, "0.25", "1.25")
    assert result.returncode == 0, text(result)
    trace = run(["ffmpeg", "-hide_banner", "-nostdin", "-i", str(synced),
                 "-map", "0:a:0", "-af", "ashowinfo", "-f", "null", "-"])
    first = re.search(r"n:0 pts:\S+ pts_time:([0-9.]+)", text(trace))
    assert first, text(trace)
    # The track enters 0.25 s into the cut. AAC priming may lead by ~21 ms.
    assert abs(float(first[1]) - 0.25) < 0.03, first[0]
    check("preserve source audio offset after trimming")

    muted = directory / "muted.mp4"
    result = batch(binary, muted, source, "0.5", "1.0", "none", mute=True)
    assert result.returncode == 0, text(result)
    duration, has_audio, _ = probe(muted)
    assert not has_audio
    check("mp4 mute removes audio")
    # With no audio, the final encoder timestamp may precede the end of the clip.
    assert abs(duration - 0.5) <= 0.01, duration
    assert f"{duration:.3f}s".encode() in result.stdout.split(), (duration, result.stdout)
    check("reported duration matches the finished MP4")

    silent_output = directory / "silent-output.mp4"
    result = batch(binary, silent_output, silent, "0.25", "0.75")
    assert result.returncode == 0, text(result)
    _, has_audio, _ = probe(silent_output)
    assert not has_audio
    check("mp4 accepts a source without audio")

    for start, end, needle in [
        ("NaN", "1", "finite"),
        ("inf", "1", "finite"),
        ("1e0", "2", "decimal"),
        ("-1", "1", "decimal"),
        ("1", "1", "END"),
        ("2", "1", "END"),
    ]:
        expect_error(binary, directory / "bad-time.mp4", source, needle, start=start, end=end)
    check("time validation")

    expect_error(binary, directory / "bad-effect.png", source, "EFFECT", effect="sepia")
    for crop_value, mask_value, needle in [
        ("1,2,3", "-", "CROP"),
        ("0,0,0,10", "-", "CROP"),
        ("-1,0,10,10", "-", "CROP"),
        ("90,0,10,10", "-", "CROP"),
        ("4294967295,0,2,2", "-", "CROP"),
        ("8,8,64,48", "60,0,10,10", "MASK"),
        ("8,8,64,48", "0,0,65,10", "MASK"),
    ]:
        expect_error(binary, directory / "bad-rect.png", source, needle, effect="negative", crop=crop_value, mask=mask_value)
    check("crop and mask bounds")

    for unsafe_input in ["https://example.invalid/clip.mp4", "file:///tmp/clip.mp4", "concat:/tmp/list.txt", "-protocol_whitelist"]:
        expect_error(binary, directory / "bad-input.png", Path(unsafe_input), "local regular file")
    playlist = directory / "playlist.m3u8"
    playlist.write_text("#EXTM3U\n#EXTINF:1,\nhttps://example.invalid/clip.ts\n", encoding="utf-8")
    expect_error(binary, directory / "bad-playlist.png", playlist, "local regular file")
    renamed_playlist = directory / "playlist.mp4"
    renamed_playlist.write_text("#EXTM3U\n#EXTINF:1,\nhttps://example.invalid/clip.ts\n", encoding="utf-8")
    expect_error(binary, directory / "bad-renamed-playlist.png", renamed_playlist, "ffmpeg")
    check("local single-file input enforcement")

    expect_error(binary, directory / "bad.gif", source, "OUT")
    expect_error(binary, directory / "frame%03d.png", source, "OUT")
    result = run([str(binary), "video", str(directory / "bad-flag.png"), str(source), "0", "1", "none", "-", "-", "unmute"])
    assert result.returncode != 0 and "mute" in text(result).lower()
    check("output mode and optional flag validation")

    existing = directory / "existing.mp4"
    existing.write_bytes(b"keep me")
    result = batch(binary, existing, source)
    assert result.returncode != 0
    assert existing.read_bytes() == b"keep me"
    check("atomic no-overwrite")
    verify_private_output(binary, source, directory)

    expect_error(binary, directory / "no-frames.mp4", source, "frame", start="3", end="4")
    check("empty and frameless jobs")

    empty_path = directory / "empty-path"
    empty_path.mkdir()
    environment = dict(os.environ)
    environment["PATH"] = str(empty_path)
    environment.pop("DARKROOM_FFMPEG_DIR", None)
    result = batch(binary, directory / "missing-ffmpeg.png", source, env=environment)
    assert result.returncode != 0 and "ffmpeg" in text(result).lower(), text(result)
    assert not (directory / "missing-ffmpeg.png").exists()
    check("missing ffmpeg diagnostic")

    installed = shutil.which("ffmpeg")
    assert installed, "the fixture generator needs ffmpeg"
    environment["DARKROOM_FFMPEG_DIR"] = str(Path(installed).absolute().parent)
    configured = directory / "configured tool.png"
    result = batch(binary, configured, source, "0.5", "0.75", env=environment)
    assert result.returncode == 0, text(result)
    assert decode_frames(configured)[2] == [source_frame]
    check("configured FFmpeg handles probing and rendering without a shell PATH")

    for index, folder in enumerate((".", str(empty_path))):
        invalid = directory / f"bad-tool-{index}.png"
        environment = dict(os.environ, DARKROOM_FFMPEG_DIR=folder)
        result = batch(binary, invalid, source, env=environment)
        assert result.returncode != 0 and "ffmpeg" in text(result).lower(), text(result)
        assert "DARKROOM_FFMPEG_DIR" in text(result), text(result)
        assert not invalid.exists()
    check("invalid tool directories never fall back to an unrelated FFmpeg on PATH")


def verify_launch_services(binary: Path, directory: Path) -> None:
    """Launch the signed app through macOS with no inherited FFmpeg settings."""
    bundle = binary.parents[2]
    assert bundle.suffix == ".app" and binary.parent.name == "MacOS", "--bin must point inside the .app"
    source = directory / "source.mp4"
    original = source.read_bytes()
    env = dict(os.environ, PATH="/usr/bin:/bin:/usr/sbin:/sbin")
    env.pop("DARKROOM_FFMPEG_DIR", None)

    def launch(operation: str, output: Path, *arguments: str) -> None:
        stdout, stderr = output.with_suffix(".out"), output.with_suffix(".err")
        stdout.touch()
        stderr.touch()
        result = run([
            "/usr/bin/open", "-ng", "--stdout", str(stdout), "--stderr", str(stderr), str(bundle),
            "--args", operation, str(output), *arguments,
        ], env=env)
        assert result.returncode == 0, text(result)
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline and not stderr.stat().st_size and not output.exists():
            time.sleep(0.05)
        assert output.is_file(), stderr.read_text() or stdout.read_text() or "Launch Services timed out"
        assert source.read_bytes() == original

    output = directory / "launch.png"
    settings = (str(source), "0.5", "0.75", "negative", "-", "-")
    launch("video", output, *settings)
    assert decode_frames(output)[2] == decode_frames(directory / "negative.png")[2]
    check("macOS Launch Services finds configured FFmpeg with only system binaries on PATH")

    project = directory / "launch-project.dcut"
    reopened = directory / "launch-reopened.png"
    launch("video", project, *settings)
    launch("render", reopened, str(project))
    assert decode_frames(reopened)[2] == decode_frames(output)[2]
    check("macOS Launch Services saves and renders a project with no inherited FFmpeg settings")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, default=ROOT / "target" / "debug" / "euv-darkroom")
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--effect-mix-only", action="store_true", help="run only the EFFECT @N regression")
    parser.add_argument("--launch-services", action="store_true", help="also launch the configured macOS .app")
    parser.add_argument("--json-out", type=Path)
    arguments = parser.parse_args()
    binary = arguments.bin.resolve()
    if not arguments.skip_build:
        environment = dict(os.environ)
        environment["CARGO_BUILD_JOBS"] = "4"
        result = run(["cargo", "build", "--locked", "-p", "euv-darkroom", "--bin", "euv-darkroom"], env=environment)
        if result.returncode != 0:
            print(text(result))
            return result.returncode
    if not binary.exists():
        print(f"missing binary: {binary}")
        return 2
    with tempfile.TemporaryDirectory(prefix="darkroom-movie-", dir=os.environ.get("TMPDIR")) as temporary:
        try:
            if arguments.effect_mix_only:
                source = Path(temporary) / "source.mp4"
                make_fixture(source)
                check("lavfi fixtures")
                verify_effect_mix(binary, source, Path(temporary))
            else:
                verify(binary, Path(temporary))
            if arguments.launch_services:
                verify_launch_services(binary, Path(temporary))
        except AssertionError as error:
            REPORT["error"] = str(error)
            print(json.dumps(REPORT, indent=2, sort_keys=True))
            if arguments.json_out:
                arguments.json_out.write_text(json.dumps(REPORT, indent=2, sort_keys=True) + "\n", encoding="utf-8")
            return 1
    REPORT["status"] = "passed"
    rendered = json.dumps(REPORT, indent=2, sort_keys=True)
    print(rendered)
    if arguments.json_out:
        arguments.json_out.write_text(rendered + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
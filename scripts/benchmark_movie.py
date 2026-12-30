#!/usr/bin/env python3
"""Compare decoded 4K edits or check two exports from a short 8K source."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
from statistics import median
import tempfile
from time import perf_counter

from verify_movie import ROOT, batch, ffmpeg, probe, text


def corner_frames(path: Path) -> list[bytes]:
    # Decode every frame, but send only the bottom-right pixels over the pipe.
    data = ffmpeg(["-threads", "4", "-i", str(path), "-vf", "format=rgb24,crop=384:256:iw-384:ih-256",
                   "-fps_mode", "passthrough", "-f", "rawvideo", "-"]).stdout
    size = 384 * 256 * 3
    assert len(data) == 6 * size, (path, len(data))
    return [data[i:i + size] for i in range(0, len(data), size)]


def check_8k(directory: Path, binary: Path) -> dict:
    source = directory / "moving-corner.mp4"
    ffmpeg(["-f", "lavfi", "-i", "testsrc2=size=7680x4320:rate=24:duration=0.25",
            "-vf", "drawbox=x=7520:y=4200:w=96:h=80:color=red:t=fill:enable='mod(n,2)'",
            "-threads", "4", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", str(source)])
    original = hashlib.sha256(source.read_bytes()).hexdigest()
    reference = corner_frames(source)
    marker = 3 * (176 * 384 + 272)
    assert all(abs(a[marker] - b[marker]) > 200 for a, b in zip(reference, reference[1:]))
    results = {}
    for width, height, crop in [(7680, 4320, "-"), (3840, 2160, "3840,2160,3840,2160")]:
        dimensions = f"{width}x{height}"
        output = directory / f"{dimensions}.mp4"
        mask = f"{width - 257},{height - 145},257,145"
        start = perf_counter()
        result = batch(binary, output, source, "0", "0.25", "negative", crop, mask, mute=True)
        elapsed = perf_counter() - start
        assert result.returncode == 0 and b"6 frame(s)" in result.stdout, text(result)
        duration, audio, header = probe(output)
        assert not audio and duration == 0.25 and dimensions in header, header
        frames = corner_frames(output)
        # Samples include the last pixel, a moving marker and the untouched area on each side.
        errors = []
        for before, after in zip(reference, frames):
            for x, y in [(16, 16), (64, 200), (320, 46), (176, 148), (272, 176), (383, 255)]:
                i = 3 * (y * 384 + x)
                expected = before[i:i + 3]
                if x >= 127 and y >= 111:
                    expected = bytes(255 - channel for channel in expected)
                errors.extend(abs(a - b) for a, b in zip(expected, after[i:i + 3]))
        assert max(errors) <= 15, (dimensions, max(errors))
        results[dimensions] = {"frames": len(frames), "seconds": elapsed, "max_sample_error": max(errors)}
    assert hashlib.sha256(source.read_bytes()).hexdigest() == original
    return {"source_sha256": original, "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
            "exports": results}


def frame_hashes(path: Path) -> list[bytes]:
    data = ffmpeg(["-i", str(path), "-pix_fmt", "rgb24", "-f", "framehash", "-hash", "sha256", "-"]).stdout
    rows = [row for row in data.splitlines() if not row.startswith(b"#")]
    assert len(rows) == 12, (path, len(rows))
    return rows


def benchmark(directory: Path, binaries: dict[str, Path]) -> dict:
    source = directory / "pattern.mp4"
    ffmpeg(["-f", "lavfi", "-i", "testsrc2=size=3840x2160:rate=24:duration=0.5",
            "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", str(source)])
    original = hashlib.sha256(source.read_bytes()).hexdigest()
    trials: dict[str, list[float]] = {name: [] for name in binaries}
    outputs = []
    for index in range(6):
        for name in (reversed(binaries) if index % 2 else binaries):
            out = directory / f"{name}-{index}.mp4"
            start = perf_counter()
            result = batch(binaries[name], out, source, "0", "0.5", "negative", "-", "113,211,513,289", mute=True)
            elapsed = perf_counter() - start
            assert result.returncode == 0, text(result)
            assert b"12 frame(s)" in result.stdout and b"0.500s" in result.stdout, result.stdout
            if index:
                trials[name].append(elapsed)
            outputs.append(out)
    reference = frame_hashes(outputs[0])
    for output in outputs[1:]:
        assert frame_hashes(output) == reference, f"Decoded RGB or timestamps differ: {output.name}"
    assert original == hashlib.sha256(source.read_bytes()).hexdigest()
    medians = {name: median(values) for name, values in trials.items()}
    report = {
        "source_sha256": original,
        "decoded_framehash_sha256": hashlib.sha256(b"\n".join(reference)).hexdigest(),
        "binary_sha256": {name: hashlib.sha256(path.read_bytes()).hexdigest() for name, path in binaries.items()},
        "trials_s": trials, "medians_s": medians,
    }
    if "baseline" in medians:
        report["speedup"] = medians["baseline"] / medians["current"]
    return report


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=ROOT / "target/release/euv-darkroom")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--baseline", type=Path, help="optional previous binary, run in alternating order")
    mode.add_argument("--check-8k", action="store_true", help="instead verify 8K and cropped 4K corner masks")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions must be enabled")
    binaries = {}
    if args.baseline:
        if args.baseline.samefile(args.bin):
            parser.error("choose two distinct binaries")
        binaries["baseline"] = args.baseline.resolve(strict=True)
    binaries["current"] = args.bin.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="darkroom-benchmark-") as directory:
        report = check_8k(Path(directory), binaries["current"]) if args.check_8k else benchmark(Path(directory), binaries)
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()

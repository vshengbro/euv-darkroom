"""Verify CLI selection refinements against an independent integer-disk oracle."""
import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits

from verify_luminosity import digest, project


OPERATIONS = ("expand", "contract", "rim")


def disk_offsets(radius):
    assert 1 <= radius <= 32
    return tuple((dy, dx)
                 for dy in range(-radius, radius + 1)
                 for dx in range(-radius, radius + 1)
                 if dy * dy + dx * dx <= radius * radius)


def disk_oracle(values, operation, radius):
    """Direct closed integer Euclidean disk, ignoring samples outside canvas."""
    assert operation in OPERATIONS
    height, width = values.shape
    low = np.full_like(values, np.inf)
    high = np.full_like(values, -np.inf)
    for dy, dx in disk_offsets(radius):
        dst_y0, dst_y1 = max(0, -dy), min(height, height - dy)
        dst_x0, dst_x1 = max(0, -dx), min(width, width - dx)
        if dst_y0 >= dst_y1 or dst_x0 >= dst_x1:
            continue
        dst_y = slice(dst_y0, dst_y1)
        dst_x = slice(dst_x0, dst_x1)
        src_y = slice(dst_y0 + dy, dst_y1 + dy)
        src_x = slice(dst_x0 + dx, dst_x1 + dx)
        if operation == "expand":
            high[dst_y, dst_x] = np.maximum(high[dst_y, dst_x], values[src_y, src_x])
        else:
            low[dst_y, dst_x] = np.minimum(low[dst_y, dst_x], values[src_y, src_x])
    if operation == "expand":
        return high
    if operation == "contract":
        return low
    return np.subtract(values, low, dtype=np.float32)


def scalar_oracle(values, operation, radius):
    """Deliberately scalar reference used only to self-test disk_oracle."""
    height, width = values.shape
    result = np.empty_like(values)
    offsets = disk_offsets(radius)
    for y in range(height):
        for x in range(width):
            samples = [values[y + dy, x + dx] for dy, dx in offsets
                       if 0 <= y + dy < height and 0 <= x + dx < width]
            if operation == "expand":
                result[y, x] = max(samples)
            elif operation == "contract":
                result[y, x] = min(samples)
            else:
                result[y, x] = np.float32(values[y, x] - min(samples))
    return result


def self_test_oracle():
    assert len(disk_offsets(1)) == 5
    assert len(disk_offsets(2)) == 13
    rng = np.random.default_rng(271828)
    cases = (
        np.array([[.2, .7, .1], [.9, .4, .8], [.3, .6, .5]], dtype="f4"),
        np.array([[.25]], dtype="f4"),
        np.array([[.1, .9, .3, .7, .2]], dtype="f4"),
        np.array([[.1], [.9], [.3], [.7], [.2]], dtype="f4"),
        rng.random((7, 9), dtype=np.float32),
    )
    checks = 0
    for values in cases:
        for radius in (1, 2, 3, 32):
            for operation in OPERATIONS:
                np.testing.assert_array_equal(
                    disk_oracle(values, operation, radius),
                    scalar_oracle(values, operation, radius),
                )
                checks += 1
    print(f"oracle self-test: {checks} scalar comparisons passed")


def command(binary, operation, output, source, *parameters):
    return [str(binary), operation, str(output), str(source), *map(str, parameters)]


def invoke(binary, operation, output, source, *parameters):
    original = digest(source)
    result = subprocess.run(
        command(binary, operation, output, source, *parameters),
        capture_output=True, text=True, timeout=120,
    )
    assert digest(source) == original, f"input changed: {source}"
    return result


def require_success(binary, operation, output, source, *parameters):
    assert not output.exists(), f"output already exists: {output}"
    result = invoke(binary, operation, output, source, *parameters)
    assert result.returncode == 0, (
        f"command failed ({result.returncode}): {' '.join(command(binary, operation, output, source, *parameters))}\n"
        f"stdout: {result.stdout.strip()}\nstderr: {result.stderr.strip()}"
    )
    assert output.is_file(), f"command produced no output: {output}"
    return output


def require_failure(binary, operation, output, source, *parameters):
    assert not output.exists(), f"output already exists: {output}"
    result = invoke(binary, operation, output, source, *parameters)
    assert result.returncode != 0, (
        f"command unexpectedly succeeded: {' '.join(command(binary, operation, output, source, *parameters))}"
    )
    assert not output.exists(), f"failed command left output: {output}"


def read_selection(path, shape):
    layers, active, selection = project(path)
    assert selection is not None, f"missing selection: {path}"
    values = selection.reshape(shape)
    assert values.dtype == np.float32 and np.isfinite(values).all()
    assert np.all((values >= 0) & (values <= 1))
    return layers, active, values


def check_refinement(binary, folder, source, shape, label, operation, radius):
    layers, active, selection = read_selection(source, shape)
    expected = disk_oracle(selection, operation, radius)
    assert np.any(expected > 0), f"oracle produced an empty {operation} result"
    output = folder / f"{label}-{operation}-r{radius}.darkroom"
    require_success(binary, "refine", output, source, operation, radius)
    after, after_active, actual = read_selection(output, shape)
    assert after_active == active and len(after) == len(layers)
    assert [bytes(layer[6]) for layer in after] == [bytes(layer[6]) for layer in layers], \
        "refine changed layer bytes"
    np.testing.assert_array_equal(actual, expected)
    changed = int(np.count_nonzero(actual != selection))
    print(f"{label}: {operation:8} r={radius:2} exact; {changed} selection values changed")
    return output


def synthetic_sources(binary, folder):
    height, width = 73, 91
    y, x = np.mgrid[:height, :width]
    first = .08 + .52 * x / (width - 1) + .25 * y / (height - 1)
    for cx, cy, amplitude, sigma in (
        (13, 17, .70, 2.3), (47, 29, .45, 4.1),
        (73, 54, .80, 1.7), (22, 60, .30, 7.0),
    ):
        first += amplitude * np.exp(-((x - cx) ** 2 + (y - cy) ** 2) / (2 * sigma ** 2))
    first[5, 82] += 2
    first = np.clip(first, 0, 1).astype("f4")
    second = np.clip(first * .82 + .16, 0, 1).astype("f4")
    first_path = folder / "soft-base.fits"
    second_path = folder / "soft-top.fits"
    fits.writeto(first_path, first)
    fits.writeto(second_path, second)
    pair = require_success(binary, "layers", folder / "soft-pair.darkroom", first_path, second_path)
    seed = require_success(binary, "luma", folder / "soft-select.darkroom", pair,
                           .2, .8, .4, "select")
    layers, active, selection = read_selection(seed, first.shape)
    assert len(layers) == 2 and active == 1
    assert selection.min() > 0 and selection.max() == 1
    assert np.any((selection > 0) & (selection < 1))
    assert min(selection[0].min(), selection[-1].min(),
               selection[:, 0].min(), selection[:, -1].min()) > 0
    repeat = require_success(binary, "luma", folder / "soft-select-repeat.darkroom", pair,
                             .2, .8, .4, "select")
    np.testing.assert_array_equal(read_selection(repeat, first.shape)[2], selection)
    no_selection = require_success(binary, "luma", folder / "soft-reveal.darkroom", pair,
                                   .2, .8, .4, "reveal")
    assert project(no_selection)[2] is None
    print(f"synthetic seed: {np.count_nonzero((selection > 0) & (selection < 1))} soft values; borders nonempty")
    return seed, no_selection, first.shape


def uniform_selection(binary, folder, name, image, low, high, edge):
    source = folder / f"{name}.fits"
    fits.writeto(source, np.full((17, 19), image, dtype="f4"))
    return require_success(binary, "luma", folder / f"{name}.darkroom", source,
                           low, high, edge, "select")


def verify_real(binary, horsehead, folder):
    image = fits.getdata(horsehead).astype("f4")
    assert image.ndim == 2 and image.size
    seed = require_success(binary, "stars", folder / "horsehead-stars.darkroom",
                           horsehead, 5, 3, 2, "select")
    layers, active, selection = read_selection(seed, image.shape)
    assert len(layers) == 1 and active == 0
    assert np.any(selection == 1) and np.any((selection > 0) & (selection < 1))
    print(f"HorseHead stars seed: {np.count_nonzero(selection)} selected values")
    for operation in OPERATIONS:
        check_refinement(binary, folder, seed, image.shape, "horsehead", operation, 2)


def verify(binary, horsehead, folder):
    self_test_oracle()
    seed, no_selection, shape = synthetic_sources(binary, folder)

    # A valid command comes first so a binary without refine fails for the right reason.
    for radius in (1, 2, 32):
        for operation in OPERATIONS:
            check_refinement(binary, folder, seed, shape, "soft", operation, radius)
    repeated = check_refinement(binary, folder, seed, shape, "soft-repeat", "expand", 2)
    assert repeated.read_bytes() == (folder / "soft-expand-r2.darkroom").read_bytes()

    for operation in OPERATIONS:
        for radius in (0, 33):
            require_failure(binary, "refine", folder / f"invalid-{operation}-r{radius}.darkroom",
                            seed, operation, radius)
    print("radius bounds: 0 and 33 rejected without output")

    for operation in OPERATIONS:
        require_failure(binary, "refine", folder / f"missing-{operation}.darkroom",
                        no_selection, operation, 2)
    print("missing selection: all operations rejected without output")

    empty = uniform_selection(binary, folder, "empty", .5, .9, 1, .1)
    assert not np.any(read_selection(empty, (17, 19))[2])
    for operation in OPERATIONS:
        require_failure(binary, "refine", folder / f"empty-{operation}.darkroom",
                        empty, operation, 2)
    print("empty input: all operations rejected without output")

    full = uniform_selection(binary, folder, "full", .5, .4, .6, .1)
    assert np.all(read_selection(full, (17, 19))[2] == 1)
    assert not np.any(disk_oracle(read_selection(full, (17, 19))[2], "rim", 2))
    require_failure(binary, "refine", folder / "empty-rim-result.darkroom", full, "rim", 2)
    print("empty rim result: nonempty input rejected without output")

    if horsehead is not None:
        verify_real(binary, horsehead, folder)
    print("Selection refinements, layer bytes, failure atomicity and determinism verified.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--horsehead", type=Path,
                        help="optional HorseHead.fits for stars-selected radius-2 refinements")
    args = parser.parse_args()
    if not args.binary.is_file():
        parser.error(f"binary not found: {args.binary}")
    if args.horsehead is not None and not args.horsehead.is_file():
        parser.error(f"HorseHead FITS not found: {args.horsehead}")
    with TemporaryDirectory(prefix="darkroom-refine-") as temporary:
        verify(args.binary.resolve(), args.horsehead, Path(temporary))

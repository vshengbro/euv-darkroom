"""Verify linear and radial gradient selections against an independent NumPy oracle."""
import argparse
from pathlib import Path
import shlex
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits

from verify_luminosity import digest, project


MODES = ("linear", "radial")
OPERATIONS = ("select", "add", "intersect", "subtract", "reveal")
HORSEHEAD_SHA256 = "c4bcc0bccbadf1488e4e361c0d8f04255dc344ff401fd4827139b3354eafe863"


def checked_geometry(shape, mode, endpoints):
    height, width = shape
    if mode not in MODES:
        raise ValueError(f"unknown gradient mode: {mode}")
    if len(endpoints) != 4 or any(int(value) != value for value in endpoints):
        raise ValueError("endpoints must be four integers")
    x0, y0, x1, y1 = map(int, endpoints)
    if not (0 <= x0 < width and 0 <= x1 < width and
            0 <= y0 < height and 0 <= y1 < height):
        raise ValueError("endpoint outside the image")
    if (x0, y0) == (x1, y1):
        raise ValueError("endpoints must be noncoincident")
    return x0, y0, x1, y1


def gradient_oracle(shape, mode, endpoints):
    """Direct pixel-space formula in float64, serialized as document float32."""
    height, width = shape
    x0, y0, x1, y1 = checked_geometry(shape, mode, endpoints)
    y, x = np.mgrid[:height, :width]
    x = x.astype(np.float64)
    y = y.astype(np.float64)
    x0, y0, x1, y1 = map(float, (x0, y0, x1, y1))
    dx = x - x0
    dy = y - y0
    ex = x1 - x0
    ey = y1 - y0
    if mode == "linear":
        t = (dx * ex + dy * ey) / (ex * ex + ey * ey)
    else:
        radius = np.sqrt(ex * ex + ey * ey)
        t = np.sqrt(dx * dx + dy * dy) / radius
    t = np.clip(t, 0.0, 1.0)
    return (1.0 - (3.0 * t * t - 2.0 * t * t * t)).astype("f4")


def scalar_gradient(shape, mode, endpoints):
    """Scalar float64 cross-check; intentionally does not call gradient_oracle."""
    height, width = shape
    x0, y0, x1, y1 = checked_geometry(shape, mode, endpoints)
    ex, ey = x1 - x0, y1 - y0
    result = np.empty(shape, dtype="f4")
    for y in range(height):
        for x in range(width):
            dx, dy = x - x0, y - y0
            if mode == "linear":
                t = (dx * ex + dy * ey) / (ex * ex + ey * ey)
            else:
                t = np.sqrt(dx * dx + dy * dy) / np.sqrt(ex * ex + ey * ey)
            t = min(1.0, max(0.0, t))
            result[y, x] = 1.0 - (3.0 * t * t - 2.0 * t * t * t)
    return result


def selection_oracle(previous, generated, operation):
    if operation in ("select", "reveal"):
        return generated.copy()
    assert operation in ("add", "intersect", "subtract")
    assert previous is not None, f"{operation} requires a prior selection"
    if operation == "add":
        return np.maximum(previous, generated)
    if operation == "intersect":
        return previous * generated
    return previous * (np.float32(1) - generated)


def scalar_selection(previous, generated, operation):
    result = np.empty_like(generated)
    for index in np.ndindex(generated.shape):
        old = None if previous is None else float(previous[index])
        new = float(generated[index])
        if operation in ("select", "reveal"):
            value = new
        else:
            assert old is not None, f"{operation} requires a prior selection"
            if operation == "add":
                value = max(old, new)
            elif operation == "intersect":
                value = old * new
            elif operation == "subtract":
                value = old * (1.0 - new)
            else:
                raise ValueError(operation)
        result[index] = value
    return result


def self_test_oracle():
    cases = (
        ((1, 7), "linear", (0, 0, 6, 0)),
        ((7, 1), "linear", (0, 6, 0, 0)),
        ((5, 7), "linear", (0, 2, 6, 2)),
        ((5, 7), "linear", (6, 4, 0, 4)),
        ((8, 11), "linear", (2, 6, 9, 1)),
        ((1, 7), "radial", (3, 0, 6, 0)),
        ((7, 1), "radial", (0, 3, 0, 6)),
        ((8, 11), "radial", (4, 3, 9, 7)),
    )
    checks = 0
    for shape, mode, endpoints in cases:
        actual = gradient_oracle(shape, mode, endpoints)
        expected = scalar_gradient(shape, mode, endpoints)
        np.testing.assert_array_equal(actual, expected)
        assert actual.dtype == np.float32 and np.isfinite(actual).all()
        assert np.all((actual >= 0) & (actual <= 1))
        x0, y0, x1, y1 = endpoints
        assert actual[y0, x0] == 1 and actual[y1, x1] == 0
        checks += 1

    horizontal = gradient_oracle((5, 7), "linear", (0, 2, 6, 2))
    reverse = gradient_oracle((5, 7), "linear", (6, 2, 0, 2))
    np.testing.assert_allclose(horizontal[2, 3], .5, rtol=0, atol=1e-7)
    np.testing.assert_array_equal(reverse, horizontal[:, ::-1])
    radial = gradient_oracle((5, 7), "radial", (3, 2, 6, 2))
    assert radial[2, 3] == 1 and radial[2, 6] == 0
    assert 0 < radial[2, 4] < 1

    rng = np.random.default_rng(271828)
    previous = rng.random((9, 13), dtype=np.float32)
    generated = rng.random((9, 13), dtype=np.float32)
    for operation in OPERATIONS:
        np.testing.assert_array_equal(
            selection_oracle(previous, generated, operation),
            scalar_selection(previous, generated, operation),
        )
        checks += 1
    for shape, mode, endpoints in (
        ((3, 4), "linear", (-1, 0, 1, 1)),
        ((3, 4), "linear", (0, 0, 4, 1)),
        ((3, 4), "linear", (0, 0, 0, 0)),
        ((3, 4), "radial", (0, 0, 1.5, 1)),
        ((3, 4), "diagonal", (0, 0, 1, 1)),
    ):
        try:
            gradient_oracle(shape, mode, endpoints)
        except ValueError:
            checks += 1
        else:
            raise AssertionError(f"invalid geometry accepted: {mode} {endpoints}")
    print(f"oracle self-test: {checks} scalar/boundary comparisons passed")


def command(binary, operation, output, source, *parameters):
    return [str(binary), operation, str(output), str(source), *map(str, parameters)]


def command_text(args):
    return shlex.join(args)


def invoke(binary, operation, output, source, *parameters):
    before = digest(source) if source.is_file() else None
    args = command(binary, operation, output, source, *parameters)
    result = subprocess.run(args, capture_output=True, text=True, timeout=120)
    if before is not None:
        assert digest(source) == before, f"input changed: {source}"
    return result


def require_success(binary, operation, output, source, *parameters):
    assert not output.exists(), f"output already exists: {output}"
    result = invoke(binary, operation, output, source, *parameters)
    assert result.returncode == 0, (
        f"command failed ({result.returncode}): {command_text(command(binary, operation, output, source, *parameters))}\n"
        f"stdout: {result.stdout.strip()}\nstderr: {result.stderr.strip()}"
    )
    assert output.is_file(), f"command produced no output: {output}"
    return output


def require_failure(binary, operation, output, source, *parameters):
    assert not output.exists(), f"failure-test output already exists: {output}"
    result = invoke(binary, operation, output, source, *parameters)
    assert result.returncode != 0, (
        f"command unexpectedly succeeded: {command_text(command(binary, operation, output, source, *parameters))}"
    )
    assert not output.exists(), f"failed command left output: {output}"
    return result


def read_selection(path, shape):
    layers, active, selection = project(path)
    assert selection is not None, f"missing selection: {path}"
    values = selection.reshape(shape)
    assert values.dtype == np.float32 and np.isfinite(values).all()
    assert np.all((values >= 0) & (values <= 1))
    return layers, active, values


def check_gradient(binary, folder, source, shape, label, mode, endpoints, operation, expected):
    output = folder / f"{label}-{mode}-{operation}.darkroom"
    require_success(binary, "gradient", output, source, mode, *endpoints, operation)
    before, before_active, _ = project(source)
    after, after_active, selection = project(output)
    assert len(after) == len(before) and after_active == before_active
    for index, (old_layer, new_layer) in enumerate(zip(before, after)):
        np.testing.assert_array_equal(new_layer[0], old_layer[0])
        assert new_layer[3:6] == old_layer[3:6], "layer visibility/opacity/blend changed"
        if operation == "reveal" and index == after_active:
            assert new_layer[2] == 1 and new_layer[1] is not None
        else:
            assert bytes(new_layer[6]) == bytes(old_layer[6]), "gradient changed layer bytes"
    if operation == "reveal":
        assert selection is None, "reveal did not clear the selection"
        actual = after[after_active][1].reshape(shape)
    else:
        assert selection is not None, f"{operation} did not store a selection"
        actual = selection.reshape(shape)
    assert actual.dtype == np.float32 and np.isfinite(actual).all()
    assert np.all((actual >= 0) & (actual <= 1))
    np.testing.assert_allclose(actual, expected, rtol=0, atol=3e-7)
    if operation in ("select", "reveal"):
        x0, y0, x1, y1 = endpoints
        assert actual[y0, x0] == 1 and actual[y1, x1] == 0, "gradient endpoint bits changed"
    error = float(np.max(np.abs(actual.astype("f8") - expected.astype("f8"))))
    full = int(np.count_nonzero(actual == 1))
    soft = int(np.count_nonzero((actual > 0) & (actual < 1)))
    zero = int(np.count_nonzero(actual == 0))
    alpha = before[before_active][0][:, 3].reshape(shape)
    transparent = int(np.count_nonzero(alpha == 0))
    print(f"{label}: {mode:6} {operation:8} max_error={error:.3g}; full={full} soft={soft} zero={zero} transparent={transparent}")
    return output


def evaluate(binary, folder, source, shape, label, linear, radial):
    _, _, selection = project(source)
    assert selection is None
    linear_values = gradient_oracle(shape, "linear", linear)
    radial_values = gradient_oracle(shape, "radial", radial)
    geometries = (("linear", linear, linear_values), ("radial", radial, radial_values))
    for _, _, values in geometries:
        assert np.any((values > 0) & (values < 1))

    linear_select = check_gradient(binary, folder, source, shape, label, "linear", linear,
                                   "select", linear_values)
    radial_select = check_gradient(binary, folder, source, shape, label, "radial", radial,
                                   "select", radial_values)
    check_gradient(binary, folder, radial_select, shape, label + "-replace", "linear", linear,
                   "select", linear_values)
    selected = {"linear": linear_select, "radial": radial_select}
    generated = {"linear": linear_values, "radial": radial_values}
    added = None
    for mode, endpoints, _ in geometries:
        previous = generated["radial" if mode == "linear" else "linear"]
        for operation in ("add", "intersect", "subtract"):
            expected = selection_oracle(previous, generated[mode], operation)
            assert np.any(expected > 0), f"oracle {mode} {operation} result is empty"
            output = check_gradient(binary, folder, selected["radial" if mode == "linear" else "linear"],
                                    shape, label, mode, endpoints, operation, expected)
            if mode == "radial" and operation == "add":
                added = output
        check_gradient(binary, folder, source, shape, label, mode, endpoints,
                       "reveal", generated[mode])
    check_gradient(binary, folder, radial_select, shape, label + "-selected-reveal", "radial", radial,
                   "reveal", radial_values)

    repeated = check_gradient(binary, folder, source, shape, label + "-repeat", "radial", radial,
                              "select", radial_values)
    assert repeated.read_bytes() == radial_select.read_bytes(), "gradient output is not deterministic"
    assert added is not None
    roundtrip = require_success(binary, "convert", folder / f"{label}-roundtrip.darkroom", added)
    assert roundtrip.read_bytes() == added.read_bytes(), "project round trip changed bytes"
    print(f"{label}: selection replacement, determinism and project round trip verified")


def synthetic_rgba(height, width, phase):
    y, x = np.mgrid[:height, :width]
    red = -1.8 + .035 * x + .012 * y + 12 * np.exp(-((x - 17) ** 2 + (y - 13) ** 2) / 90)
    green = .42 + .009 * x - .014 * y + 4.5 * np.exp(-((x - 43) ** 2 + (y - 29) ** 2) / 150)
    blue = 3.2 - .018 * x + .011 * y + 7 * np.exp(-((x - 29) ** 2 + (y - 34) ** 2) / 120)
    if phase:
        red = red * .7 + .3
        green = green * 1.4 - .2
        blue = blue * .6 + 1.1
    alpha = np.ones((height, width), dtype="f8")
    alpha[:6, :] = 0
    alpha[6:12, :] = .125
    alpha[22:29, 8:35] = 0
    alpha[31:38, 40:55] = .375
    alpha[12:18, 44:58] = .625
    image = np.stack((red, green, blue, alpha)).astype("f4")
    assert image[:3].min() < 0 and image[:3].max() > 1
    assert np.any(image[3] == 0) and np.any(image[3] == 1)
    return image


def synthetic_source(binary, folder):
    height, width = 47, 61
    bottom = synthetic_rgba(height, width, 0)
    top = synthetic_rgba(height, width, 1)
    paths = []
    for name, image in (("bottom", bottom), ("top", top)):
        path = folder / f"synthetic-{name}.fits"
        fits.writeto(path, image)
        paths.append(path)
    pair = require_success(binary, "layers", folder / "synthetic-pair.darkroom", paths[0], paths[1])
    layers, active, selection = project(pair)
    assert len(layers) == 2 and active == 1 and selection is None
    for layer, image in zip(layers, (bottom, top)):
        np.testing.assert_array_equal(layer[0], image.reshape(4, -1).T)
    masked = require_success(binary, "luma", folder / "synthetic-masked.darkroom", pair,
                             .18, .82, .35, "reveal")
    masked_layers, masked_active, masked_selection = project(masked)
    assert masked_active == active and masked_selection is None
    assert masked_layers[active][2] == 1 and masked_layers[active][1] is not None
    assert np.any(masked_layers[active][1] > 0)
    for old, new in zip(layers, masked_layers):
        np.testing.assert_array_equal(new[0], old[0])
        assert new[3:6] == old[3:6]
    print("synthetic source: two signed/HDR RGBA layers, transparent pixels and an existing active mask")
    return masked, (height, width)


def binary_selection_source(binary, folder):
    image = np.zeros((11, 13), dtype="f4")
    image[5, 4] = 1
    source = folder / "binary-seed.fits"
    fits.writeto(source, image)
    base = require_success(binary, "convert", folder / "binary-seed.darkroom", source)
    selected = require_success(binary, "luma", folder / "binary-selected.darkroom", base,
                               .4, 1, .1, "select")
    expected = np.zeros_like(image)
    expected[5, 4] = 1
    np.testing.assert_array_equal(read_selection(selected, image.shape)[2], expected)
    return selected, image.shape


def empty_selection_source(binary, folder):
    image = np.full((7, 9), .5, dtype="f4")
    source = folder / "empty-seed.fits"
    fits.writeto(source, image)
    base = require_success(binary, "convert", folder / "empty-seed.darkroom", source)
    selected = require_success(binary, "luma", folder / "empty-selected.darkroom", base,
                               .9, 1, .1, "select")
    assert not np.any(read_selection(selected, image.shape)[2])
    return selected, image.shape


def verify_failures(binary, folder, source, shape):
    for operation in ("add", "intersect", "subtract"):
        require_failure(binary, "gradient", folder / f"missing-{operation}.darkroom", source,
                        "linear", 0, 0, shape[1] - 1, shape[0] - 1, operation)
    print("missing selection: add/intersect/subtract rejected without output")

    invalid = (
        ("negative", "linear", -1, 0, 1, 1, "select"),
        ("x-bound", "linear", 0, 0, shape[1], 1, "select"),
        ("y-bound", "radial", 0, shape[0], 1, 1, "select"),
        ("coincident", "linear", 2, 3, 2, 3, "select"),
        ("fractional", "radial", 0, 0, 1.5, 1, "select"),
        ("mode", "diagonal", 0, 0, 1, 1, "select"),
        ("operation", "linear", 0, 0, 1, 1, "multiply"),
    )
    for name, mode, x0, y0, x1, y1, operation in invalid:
        require_failure(binary, "gradient", folder / f"invalid-{name}.darkroom", source,
                        mode, x0, y0, x1, y1, operation)
    require_failure(binary, "gradient", folder / "missing-input.darkroom",
                    folder / "does-not-exist.darkroom", "linear", 0, 0, 1, 1, "select")
    print("invalid modes, operations, integer/bounds/coincidence checks rejected without output")

    sentinel = folder / "no-clobber.darkroom"
    sentinel.write_bytes(b"existing output must survive\n")
    result = invoke(binary, "gradient", sentinel, source, "linear", 0, 0, 1, 1, "select")
    assert result.returncode != 0, "gradient overwrote an existing output"
    assert sentinel.read_bytes() == b"existing output must survive\n"
    print("no-clobber: existing output rejected and preserved byte-for-byte")

    binary_seed, seed_shape = binary_selection_source(binary, folder)
    # NumPy stores [row, column]; CLI arguments are (x, y). The transposed
    # center misses the seed, whereas the true center erases it completely.
    prior = read_selection(binary_seed, seed_shape)[2]
    miss = (5, 4, 6, 4)
    hit = (4, 5, 5, 5)
    assert np.array_equal(prior * (1 - gradient_oracle(seed_shape, "radial", miss)), prior)
    assert not np.any(prior * (1 - gradient_oracle(seed_shape, "radial", hit)))
    check_gradient(binary, folder, binary_seed, seed_shape, "off-center", "radial", miss,
                   "subtract", prior)
    require_failure(binary, "gradient", folder / "empty-intersect-result.darkroom", binary_seed,
                    "radial", 1, 1, 2, 1, "intersect")
    require_failure(binary, "gradient", folder / "empty-subtract-result.darkroom", binary_seed,
                    "radial", *hit, "subtract")
    print("empty intersect/subtract results rejected without output")

    empty, empty_shape = empty_selection_source(binary, folder)
    require_failure(binary, "gradient", folder / "empty-prior-intersect.darkroom", empty,
                    "linear", 0, 0, empty_shape[1] - 1, 0, "intersect")
    require_failure(binary, "gradient", folder / "empty-prior-subtract.darkroom", empty,
                    "linear", 0, 0, empty_shape[1] - 1, 0, "subtract")
    generated = gradient_oracle(empty_shape, "linear", (0, 0, empty_shape[1] - 1, 0))
    check_gradient(binary, folder, empty, empty_shape, "empty-prior", "linear",
                   (0, 0, empty_shape[1] - 1, 0), "add", generated)
    print("empty prior selection: add succeeds; empty-result operations reject")


def verify_real(binary, horsehead, folder):
    image = fits.getdata(horsehead).astype("f4")
    assert image.shape == (893, 891)
    assert digest(horsehead).hex() == HORSEHEAD_SHA256, f"unexpected HorseHead sample: {horsehead}"
    base = require_success(binary, "convert", folder / "horsehead-base.darkroom", horsehead)
    evaluate(binary, folder, base, image.shape, "horsehead",
             (68, 731, 822, 117), (143, 665, 506, 241))


def verify(binary, horsehead, folder):
    self_test_oracle()
    source, shape = synthetic_source(binary, folder)
    source_hash = digest(source)
    evaluate(binary, folder, source, shape, "synthetic",
             (4, 35, 47, 3), (7, 29, 7, 7))
    verify_failures(binary, folder, source, shape)
    assert digest(source) == source_hash
    if horsehead is not None:
        horse_hash = digest(horsehead)
        verify_real(binary, horsehead, folder)
        assert digest(horsehead) == horse_hash
    print("Gradient selections, reveal masks, layer pixels, failure atomicity and source hashes verified.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--horsehead", type=Path,
                        help="optional unmodified Astropy HorseHead.fits sample")
    args = parser.parse_args()
    if not args.binary.is_file():
        parser.error(f"binary not found: {args.binary}")
    if args.horsehead is not None and not args.horsehead.is_file():
        parser.error(f"HorseHead FITS not found: {args.horsehead}")
    with TemporaryDirectory(prefix="darkroom-gradient-") as temporary:
        verify(args.binary.resolve(), args.horsehead.resolve() if args.horsehead else None,
               Path(temporary))

"""Verify CLI stamp strokes against an independent NumPy/FITS oracle.

The oracle works in pixel space with float64 Euclidean point-to-segment
distances.  It never imports or calls Rust painting code.  Valid outputs are
inspected as raw v2/v3 projects so transparent hidden RGB is not lost through a
rendered FITS export.
"""
import argparse
import math
from pathlib import Path
import shlex
import struct
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits

from verify_luminosity import current_fixture, digest, project


ROOT = Path(__file__).resolve().parents[1]
POINT_LIMIT = 65536
# macOS ARG_MAX is 1 MiB.  Even 65,536 two-coordinate destinations cannot be
# passed as separate argv entries on this host (the argv pointers alone hit
# the limit), so exercise a large reachable path and check the exact boundary
# in the Python oracle.  The native parser's 65,536 guard needs a Rust-side
# argument-count test or a host with a larger ARG_MAX.
CLI_STRESS_POINTS = 16384


def checked_path(points):
    if not 1 <= len(points) <= POINT_LIMIT:
        raise ValueError("stamp requires 1..=65536 destinations")
    result = []
    for point in points:
        if len(point) != 2:
            raise ValueError("each destination must contain X and Y")
        x, y = point
        if int(x) != x or int(y) != y:
            raise ValueError("stamp coordinates must be integers")
        result.append((int(x), int(y)))
    return tuple(result)


def checked_parameters(radius, hardness, opacity):
    radius, hardness, opacity = map(float, (radius, hardness, opacity))
    if not math.isfinite(radius) or not 1 <= radius <= 250:
        raise ValueError("radius must be finite and in 1..=250")
    if not math.isfinite(hardness) or not 0 <= hardness <= 1:
        raise ValueError("hardness must be finite and in 0..=1")
    if not math.isfinite(opacity) or not 0 < opacity <= 1:
        raise ValueError("opacity must be finite and in (0, 1]")
    return radius, hardness, opacity


def coverage_oracle(shape, points, radius, hardness):
    """Maximum smooth capsule coverage over the polyline, in float64.

    Out-of-canvas vertices are discarded as skipped destination samples.  A
    single remaining vertex, including repeated vertices, is a degenerate
    segment and therefore a disk.  Coverage is a maximum, never a sum.
    """
    height, width = shape
    points = checked_path(points)
    radius, hardness, _ = checked_parameters(radius, hardness, 1)
    valid = [(x, y) for x, y in points if 0 <= x < width and 0 <= y < height]
    if not valid:
        return np.zeros(shape, dtype=np.float64)

    y, x = np.mgrid[:height, :width]
    x = x.astype(np.float64)
    y = y.astype(np.float64)
    nearest2 = np.full(shape, np.inf, dtype=np.float64)
    segments = list(zip(valid, valid[1:])) or [(valid[0], valid[0])]
    for (x0, y0), (x1, y1) in segments:
        x0, y0, x1, y1 = map(float, (x0, y0, x1, y1))
        dx, dy = x1 - x0, y1 - y0
        length2 = dx * dx + dy * dy
        px, py = x - x0, y - y0
        if length2 == 0:
            distance2 = px * px + py * py
        else:
            # Compute the squared residual before dividing. Projecting first
            # can move a point just past an exactly tangent hard edge.
            scale = np.clip(px * dx + py * dy, 0.0, length2)
            distance2 = ((px * length2 - scale * dx) ** 2 +
                         (py * length2 - scale * dy) ** 2) / (length2 * length2)
        np.minimum(nearest2, distance2, out=nearest2)

    distance = np.sqrt(nearest2)
    inner = hardness * radius
    if hardness == 1:
        return (distance <= radius).astype(np.float64)
    coverage = np.zeros(shape, dtype=np.float64)
    coverage[distance <= inner] = 1.0
    soft = (distance > inner) & (distance < radius)
    t = (radius - distance[soft]) / (radius - inner)
    coverage[soft] = t * t * (3.0 - 2.0 * t)
    return coverage


def scalar_coverage(shape, points, radius, hardness):
    """Scalar math.hypot cross-check, intentionally independent of the array code."""
    height, width = shape
    points = checked_path(points)
    radius, hardness, _ = checked_parameters(radius, hardness, 1)
    valid = [(x, y) for x, y in points if 0 <= x < width and 0 <= y < height]
    if not valid:
        return np.zeros(shape, dtype=np.float64)
    segments = list(zip(valid, valid[1:])) or [(valid[0], valid[0])]
    result = np.empty(shape, dtype=np.float64)
    inner = hardness * radius
    for row in range(height):
        for column in range(width):
            distance = math.inf
            for (x0, y0), (x1, y1) in segments:
                dx, dy = x1 - x0, y1 - y0
                length2 = dx * dx + dy * dy
                if length2 == 0:
                    closest_x, closest_y = x0, y0
                else:
                    t = ((column - x0) * dx + (row - y0) * dy) / length2
                    t = min(1.0, max(0.0, t))
                    closest_x, closest_y = x0 + t * dx, y0 + t * dy
                distance = min(distance, math.hypot(column - closest_x, row - closest_y))
            if hardness == 1:
                value = 1.0 if distance <= radius else 0.0
            elif distance <= inner:
                value = 1.0
            elif distance >= radius:
                value = 0.0
            else:
                t = (radius - distance) / (radius - inner)
                value = t * t * (3.0 - 2.0 * t)
            result[row, column] = value
    return result


def mix_rgb(destination, source, weight):
    """Float64 lerp followed by exactly one float32 cast."""
    destination = np.asarray(destination, dtype=np.float64)
    source = np.asarray(source, dtype=np.float64)
    w = np.asarray(weight, dtype=np.float64)[..., None]
    mixed = (1 - w) * destination + w * source
    return mixed.astype(np.float32)


def stamp_oracle(image, selection, shape, sx, sy, radius, hardness, opacity, points):
    """Apply the specified stamp formula to a flat raw active-layer image."""
    height, width = shape
    sx, sy = checked_path(((sx, sy),))[0]
    points = checked_path(points)
    radius, hardness, opacity = checked_parameters(radius, hardness, opacity)
    image = np.asarray(image)
    assert image.shape == (height * width, 4) and image.dtype == np.float32
    if selection is not None:
        selection = np.asarray(selection)
        assert selection.shape == (height * width,) and selection.dtype == np.float32
        assert np.all((selection >= 0) & (selection <= 1))
    result = image.copy()
    if not (0 <= sx < width and 0 <= sy < height):
        return result
    # The source translates with the stroke. Use signed offsets and retain
    # the validity mask before indexing; negative NumPy indices wrap around.
    y, x = np.divmod(np.arange(height * width, dtype=np.int64), width)
    u = x + sx - points[0][0]
    v = y + sy - points[0][1]
    visible = (u >= 0) & (u < width) & (v >= 0) & (v < height) & (image[:, 3] > 0)
    coverage = coverage_oracle(shape, points, radius, hardness).reshape(-1)
    dest = np.flatnonzero(visible & (coverage > 0))
    source = image[v[dest] * width + u[dest]]
    selected = 1.0 if selection is None else selection[dest].astype(np.float64)
    weight = opacity * source[:, 3].astype(np.float64) * selected * coverage[dest]
    eligible = weight > 0
    rows = dest[eligible]
    result[rows, :3] = mix_rgb(image[rows, :3], source[eligible, :3], weight[eligible])
    return result


def scalar_stamp(image, selection, shape, sx, sy, radius, hardness, opacity, points):
    """Scalar float64 reference used only for oracle self-tests."""
    height, width = shape
    coverage = scalar_coverage(shape, points, radius, hardness)
    result = image.copy()
    if not (0 <= sx < width and 0 <= sy < height):
        return result
    selected = np.ones(height * width, dtype=np.float64) if selection is None else selection.astype(np.float64)
    for row in range(height):
        for column in range(width):
            index = row * width + column
            u, v = sx + column - points[0][0], sy + row - points[0][1]
            if not (0 <= u < width and 0 <= v < height):
                continue
            source = image[v * width + u]
            source_alpha = float(source[3])
            destination = image[index]
            if float(destination[3]) == 0:
                continue
            weight = source_alpha * float(selected[index]) * float(opacity) * float(coverage[row, column])
            if weight == 0:
                continue
            for channel in range(3):
                value = math.fsum([float(destination[channel]) * (1 - weight), float(source[channel]) * weight])
                result[index, channel] = np.float32(value)
    return result


def self_test_oracle():
    cases = (
        ((7, 9), ((4, 3),), 3, 0.0),
        ((7, 9), ((4, 3), (4, 3), (4, 3)), 3, 0.45),
        ((7, 9), ((1, 3), (7, 3)), 2, 0.5),
        ((7, 9), ((7, 3), (1, 3)), 2, 0.5),
        ((7, 9), ((1, 3), (7, 3), (1, 3)), 2, 0.5),
        ((9, 7), ((3, 1), (3, 7)), 2, 0.5),
        ((8, 11), ((2, 6), (9, 1)), 4, 0.7),
        ((8, 11), ((2, 6), (5, 3), (9, 1)), 4, 1.0),
        ((5, 7), ((-4, 2), (10, 2)), 3, 0.5),
        ((5, 7), ((1, 2), (-3, 2), (5, 2), (9, 2)), 2, 0.5),
        ((1, 1), ((0, 0),), 1, 1.0),
    )
    checks = 0
    for shape, points, radius, hardness in cases:
        actual = coverage_oracle(shape, points, radius, hardness)
        expected = scalar_coverage(shape, points, radius, hardness)
        np.testing.assert_allclose(actual, expected, rtol=0, atol=2e-15)
        assert actual.dtype == np.float64 and np.isfinite(actual).all()
        assert np.all((actual >= 0) & (actual <= 1))
        checks += 1

    soft = coverage_oracle((7, 9), ((1, 3), (7, 3)), 2, 0.5)
    assert soft[3, 4] == 1 and soft[3, 1] == 1
    assert soft[1, 2] == 0 and 0 < soft[2, 0] < 1
    hard = coverage_oracle((7, 9), ((1, 3), (7, 3)), 2, 1)
    assert hard[1, 4] == 1 and hard[0, 4] == 0
    np.testing.assert_array_equal(
        coverage_oracle((7, 9), ((1, 3), (7, 3), (1, 3)), 2, 0.5),
        coverage_oracle((7, 9), ((1, 3), (7, 3)), 2, 0.5),
    )
    np.testing.assert_array_equal(
        coverage_oracle((7, 9), ((4, 3), (4, 3)), 3, 0.45),
        coverage_oracle((7, 9), ((4, 3),), 3, 0.45),
    )
    assert not np.any(coverage_oracle((5, 7), ((-4, 2), (10, 2)), 250, 0))
    np.testing.assert_array_equal(
        coverage_oracle((7, 9), ((1, 3), (7, 3)), 2, 0.5),
        coverage_oracle((9, 7), ((3, 1), (3, 7)), 2, 0.5).T,
    )
    boundary = checked_path([(0, 0)] * POINT_LIMIT)
    assert len(boundary) == POINT_LIMIT
    assert coverage_oracle((1, 1), boundary, 1, 1)[0, 0] == 1
    checks += 7
    rim = coverage_oracle((130, 130), ((0, 0), (90, 120)), 5, 1)
    assert rim[81, 67] == 1 and rim[81, 68] == 0, "oblique lattice rim"
    checks += 1

    rng = np.random.default_rng(314159)
    shape = (7, 9)
    image = rng.uniform(-20, 30, (np.prod(shape), 4)).astype(np.float32)
    image[:, 3] = rng.uniform(0, 1, len(image))
    image[::11, 3] = 0
    image[::11, :3] = np.array([-1e6, 2e6, -3e6], dtype=np.float32)
    selection = rng.uniform(0, 1, len(image)).astype(np.float32)
    selection[::7] = 0
    selection[1::7] = 1
    image[18, :3] = np.array([1.234567, 1e7, -3.141592], dtype=np.float32)
    image[18, 3] = 0.37
    for points in (((4, 3),), ((1, 3), (7, 3), (1, 3)), ((2, 1), (6, 5))):
        for hardness in (0.0, 0.5, 1.0):
            actual = stamp_oracle(image, selection, shape, 2, 2, 3, hardness, 0.81, points)
            expected = scalar_stamp(image, selection, shape, 2, 2, 3, hardness, 0.81, points)
            np.testing.assert_array_equal(actual, expected)
            np.testing.assert_array_equal(actual[:, 3], image[:, 3])
            np.testing.assert_array_equal(actual[image[:, 3] == 0], image[image[:, 3] == 0])
            np.testing.assert_array_equal(actual[selection == 0], image[selection == 0])
            checks += 1

    # This fixture distinguishes the required float64 mix from an f32 lerp.
    destination = np.array([1.234567, 1e7, -3.141592], dtype=np.float32)
    source = np.array([-9.876543, 123.456, 2e6], dtype=np.float32)
    exact = mix_rgb(destination, source, 0.37)
    naive = (destination + (source - destination) * np.float32(0.37)).astype(np.float32)
    assert np.any(exact != naive), "float64 discriminator was lost"
    unchanged = image.copy()
    zero_index = 2 * shape[1] + 2
    unchanged[zero_index, :3] = source
    zero_offset = stamp_oracle(unchanged, selection, shape, 2, 2, 1, 1, 1, ((2, 2),))
    assert zero_offset[zero_index, 3] == unchanged[zero_index, 3]
    np.testing.assert_array_equal(zero_offset[zero_index], unchanged[zero_index])
    np.testing.assert_array_equal(
        stamp_oracle(image, selection, shape, -1, 2, 3, 0.5, 1, ((2, 2),)), image,
    )
    transparent_source = image.copy()
    transparent_source[zero_index, 3] = 0
    np.testing.assert_array_equal(
        stamp_oracle(transparent_source, selection, shape, 2, 2, 3, 0.5, 1, ((2, 2),)),
        transparent_source,
    )
    checks += 4

    invalid = (
        (), ((0, 0),) * (POINT_LIMIT + 1), ((0.5, 0),), ((0, 0, 0),),
    )
    for points in invalid:
        try:
            checked_path(points)
        except ValueError:
            checks += 1
        else:
            raise AssertionError(f"invalid path accepted: {points!r}")
    for parameters in ((0, 0, 1), (251, 0, 1), (math.nan, 0, 1),
                       (math.inf, 0, 1), (1, -0.1, 1), (1, 1.1, 1),
                       (1, math.nan, 1), (1, 0, 0), (1, 0, -1),
                       (1, 0, 1.1), (1, 0, math.inf)):
        try:
            checked_parameters(*parameters)
        except ValueError:
            checks += 1
        else:
            raise AssertionError(f"invalid parameters accepted: {parameters!r}")
    print(f"oracle self-test: {checks} scalar, boundary, aliasing and guard comparisons passed")


def stamp_command(binary, output, source, sx, sy, radius, hardness, opacity, points):
    coordinates = [str(value) for point in points for value in point]
    return [str(binary), "stamp", str(output), str(source), str(sx), str(sy),
            str(radius), str(hardness), str(opacity), *coordinates]


def command_text(args):
    return shlex.join(args)


def invoke(binary, output, source, sx, sy, radius, hardness, opacity, points):
    before = digest(source) if source.is_file() else None
    args = stamp_command(binary, output, source, sx, sy, radius, hardness, opacity, points)
    result = subprocess.run(args, capture_output=True, text=True, timeout=180)
    if before is not None:
        assert digest(source) == before, f"input changed: {source}"
    return result


def require_success(binary, output, source, sx, sy, radius, hardness, opacity, points):
    assert not output.exists(), f"output already exists: {output}"
    result = invoke(binary, output, source, sx, sy, radius, hardness, opacity, points)
    assert result.returncode == 0, (
        f"command failed ({result.returncode}): {command_text(stamp_command(binary, output, source, sx, sy, radius, hardness, opacity, points))}\n"
        f"stdout: {result.stdout.strip()}\nstderr: {result.stderr.strip()}"
    )
    assert output.is_file(), f"command produced no output: {output}"
    return output


def require_failure(binary, output, source, sx, sy, radius, hardness, opacity, points):
    assert not output.exists(), f"failure-test output already exists: {output}"
    before_entries = ({entry.name for entry in output.parent.iterdir()}
                      if output.parent.is_dir() else None)
    result = invoke(binary, output, source, sx, sy, radius, hardness, opacity, points)
    assert result.returncode != 0, (
        "command unexpectedly succeeded: " +
        command_text(stamp_command(binary, output, source, sx, sy, radius, hardness, opacity, points))
    )
    assert not output.exists(), f"failed command left output: {output}"
    if before_entries is None:
        assert not output.parent.exists(), "failed command created an output directory"
    else:
        after_entries = {entry.name for entry in output.parent.iterdir()}
        assert after_entries == before_entries, "failed command left temporary entries behind"
    return result


def run_setup(binary, operation, output, source, *parameters):
    assert not output.exists(), f"setup output already exists: {output}"
    before = digest(source) if source.is_file() else None
    args = [str(binary), operation, str(output), *map(str, (source, *parameters))]
    result = subprocess.run(args, capture_output=True, text=True, timeout=180)
    if before is not None:
        assert digest(source) == before, f"setup input changed: {source}"
    assert result.returncode == 0, (
        f"setup command failed ({result.returncode}): {command_text(args)}\n"
        f"stdout: {result.stdout.strip()}\nstderr: {result.stderr.strip()}"
    )
    assert output.is_file(), f"setup command produced no output: {output}"
    return output


def project_header(path):
    with path.open("rb") as stream:
        return stream.read(29)


def assert_project_envelope(source, output):
    before, before_active, before_selection = project(source)
    after, after_active, after_selection = project(output)
    assert project_header(source) == project_header(output), "project header changed"
    assert len(after) == len(before) and after_active == before_active
    if before_selection is None:
        assert after_selection is None, "stamp created a selection"
    else:
        np.testing.assert_array_equal(after_selection, before_selection)
    pixel_bytes = before[before_active][0].nbytes
    for index, (old, new) in enumerate(zip(before, after)):
        assert new[2] == old[2] and new[3] == old[3]
        assert new[4] == old[4] and new[5] == old[5], "layer settings changed"
        if old[1] is None:
            assert new[1] is None, "stamp created a layer mask"
        else:
            np.testing.assert_array_equal(new[1], old[1])
        if index == before_active:
            assert bytes(new[6][:-pixel_bytes]) == bytes(old[6][:-pixel_bytes]), \
                "active layer name/settings/mask bytes changed"
        else:
            assert bytes(new[6]) == bytes(old[6]), "inactive layer bytes changed"
    return before, before_active, before_selection, after, after_active


def check_stamp(binary, folder, source, shape, label, sx, sy, radius, hardness, opacity, points):
    before, active, selection = project(source)
    # CLI parses brush arguments as f32; arithmetic thereafter is float64.
    r, h, op = (float(np.float32(v)) for v in (radius, hardness, opacity))
    expected = stamp_oracle(before[active][0], selection, shape, sx, sy, r, h, op, points)
    assert np.any(expected != before[active][0]), f"{label}: inert test fixture"
    output = folder / f"{label}.darkroom"
    require_success(binary, output, source, sx, sy, radius, hardness, opacity, points)
    before, active, selection, after, after_active = assert_project_envelope(source, output)
    assert after_active == active
    actual = after[active][0]
    if not np.array_equal(actual, expected):
        difference = np.abs(actual.astype(np.float64) - expected.astype(np.float64))
        mismatch = np.count_nonzero(np.any(actual != expected, axis=1))
        raise AssertionError(
            f"{label}: {mismatch} pixels differ from independent oracle; "
            f"max_abs={difference.max():.9g}"
        )
    np.testing.assert_array_equal(actual[:, 3], before[active][0][:, 3])
    hidden = before[active][0][:, 3] == 0
    np.testing.assert_array_equal(actual[hidden], before[active][0][hidden])
    changed = int(np.count_nonzero(np.any(actual != before[active][0], axis=1)))
    print(f"{label}: exact raw-project match; {changed} pixels changed; alpha/hidden RGB preserved")
    return output


def synthetic_rgba(height, width, phase):
    y, x = np.mgrid[:height, :width]
    red = -2.5 + .035 * x + .012 * y + 12 * np.exp(-((x - 17) ** 2 + (y - 13) ** 2) / 90)
    green = .42 + .009 * x - .014 * y + 4.5 * np.exp(-((x - 43) ** 2 + (y - 29) ** 2) / 150)
    blue = 3.2 - .018 * x + .011 * y + 7 * np.exp(-((x - 29) ** 2 + (y - 34) ** 2) / 120)
    if phase:
        red = red * .7 + .3
        green = green * 1.4 - .2
        blue = blue * .6 + 1.1
    alpha = np.ones((height, width), dtype=np.float64)
    alpha[:6, :] = 0
    alpha[6:12, :] = .25
    alpha[14:19, 6:26] = .35
    alpha[22:28, 8:20] = 0
    alpha[30:36, 35:47] = .5
    hidden = alpha == 0
    red[hidden] = -1e6 + x[hidden]
    green[hidden] = 2e6 - y[hidden]
    blue[hidden] = -3e6 + x[hidden] + y[hidden]
    image = np.stack((red, green, blue, alpha)).astype(np.float32)
    assert image[:3].min() < 0 and image[:3].max() > 1e6
    assert np.any(image[3] == 0) and np.any((image[3] > 0) & (image[3] < 1))
    return image


def synthetic_source(binary, folder):
    height, width = 41, 53
    bottom = synthetic_rgba(height, width, 0)
    top = synthetic_rgba(height, width, 1)
    paths = []
    for name, image in (("bottom", bottom), ("top", top)):
        path = folder / f"synthetic-{name}.fits"
        fits.writeto(path, image)
        paths.append(path)
    pair = run_setup(binary, "layers", folder / "synthetic-pair.darkroom", paths[0], paths[1])
    selected = run_setup(binary, "gradient", folder / "synthetic-selected.darkroom", pair,
                         "linear", 8, 16, 44, 30, "select")
    layers, active, selection = project(selected)
    assert len(layers) == 2 and active == 1 and selection is not None
    for layer, image in zip(layers, (bottom, top)):
        np.testing.assert_array_equal(layer[0], image.reshape(4, -1).T)
    values = selection.reshape(height, width)
    assert np.any(values == 0) and np.any(values == 1) and np.any((values > 0) & (values < 1))
    print("synthetic source: signed/HDR RGBA, hidden colors, partial alpha and gradient selection")
    return selected, (height, width)


def verify_synthetic(binary, folder, source, shape):
    height, width = shape
    source_hash = digest(source)

    require_failure(binary, folder / "zero-offset.darkroom", source, 8, 16, 1, 1, 1, ((8, 16),))
    point = check_stamp(binary, folder, source, shape, "single-point", 18, 16,
                        3, .35, .8, ((12, 16),))
    polyline = check_stamp(binary, folder, source, shape, "polyline-soft", 18, 16,
                           5, .6, .65, ((7, 16), (18, 16), (31, 16), (40, 20)))
    forward = check_stamp(binary, folder, source, shape, "forward", 18, 16,
                          5, .6, .65, ((7, 16), (40, 20)))
    backtrack = check_stamp(binary, folder, source, shape, "backtrack", 18, 16,
                            5, .6, .65, ((7, 16), (40, 20), (7, 16)))
    assert backtrack.read_bytes() == forward.read_bytes(), "backtracking accumulated coverage"
    repeated = check_stamp(binary, folder, source, shape, "repeated", 18, 16,
                           5, .6, .65, ((7, 16), (18, 16), (18, 16), (31, 16), (40, 20)))
    deduplicated = check_stamp(binary, folder, source, shape, "deduplicated", 18, 16,
                               5, .6, .65, ((7, 16), (18, 16), (31, 16), (40, 20)))
    assert repeated.read_bytes() == deduplicated.read_bytes(), "repeated vertices changed coverage"
    repeat = check_stamp(binary, folder, source, shape, "polyline-repeat", 18, 16,
                         5, .6, .65, ((7, 16), (18, 16), (31, 16), (40, 20)))
    assert repeat.read_bytes() == polyline.read_bytes(), "stamp output is not deterministic"

    hard = check_stamp(binary, folder, source, shape, "hard-rim", 30, 25,
                       2, 1, 1, ((14, 12), (22, 12)))
    hard_layers, hard_active, _ = project(hard)
    hard_before, _, _ = project(source)
    assert np.any(hard_layers[hard_active][0][14 * width + 18] != hard_before[hard_active][0][14 * width + 18]), \
        "hardness=1 did not include the rim"
    soft = check_stamp(binary, folder, source, shape, "soft-rim", 30, 25,
                       2, .5, 1, ((14, 12), (22, 12)))
    soft_layers, soft_active, _ = project(soft)
    rim = 14 * width + 18
    np.testing.assert_array_equal(soft_layers[soft_active][0][rim], hard_before[hard_active][0][rim])
    assert 0 < coverage_oracle(shape, ((14, 12), (22, 12)), 2, .5)[13, 13] < 1

    check_stamp(binary, folder, source, shape, "radius-one", 18, 16,
                1, 0, 1, ((12, 16),))
    check_stamp(binary, folder, source, shape, "radius-max", 18, 16,
                250, 0, 1, ((20, 20),))
    check_stamp(binary, folder, source, shape, "opacity-positive", 18, 16,
                3, .5, 1e-4, ((12, 16),))
    check_stamp(binary, folder, source, shape, "source-alpha-zero", 2, 2,
                4, .5, 1, ((7, 16), (31, 26)))
    check_stamp(binary, folder, source, shape, "target-alpha-zero", 18, 16,
                3, .4, .9, ((4, 25), (25, 25)))
    _, _, selection = project(source)
    assert selection is not None and not np.any(selection.reshape(shape)[34:37, 48:51])
    require_failure(binary, folder / 'selection-zero.darkroom', source, 18, 16,
                    1, 1, 1, ((49, 35),))
    require_failure(binary, folder / 'transparent-target.darkroom', source, 18, 16,
                    1, 1, 1, ((40, 2),))
    require_failure(binary, folder / 'transparent-source.darkroom', source, 2, 2,
                    1, 1, 1, ((30, 20),))
    require_failure(binary, folder / 'invisible-opacity.darkroom', source, 18, 16,
                    1, 0, 1e-12, ((12, 16),))
    require_failure(binary, folder / "source-outside.darkroom", source, -1, 16,
                4, .5, 1, ((7, 16), (31, 16)))
    require_failure(binary, folder / "path-outside.darkroom", source, 18, 16,
                250, 0, 1, ((-5, 16), (width + 5, 16)))
    require_failure(binary, folder / "point-outside.darkroom", source, 18, 16,
                250, 0, 1, ((width + 2, 2),))

    stress = check_stamp(binary, folder, source, shape, "large-path", 18, 16,
                         3, .35, .8, ((12, 16),) * CLI_STRESS_POINTS)
    assert stress.read_bytes() == point.read_bytes(), "large repeated path changed the result"
    print(f"large path: {CLI_STRESS_POINTS} repeated destinations matched one point; "
          f"exact {POINT_LIMIT} boundary checked in oracle (host ARG_MAX prevents CLI argv)")


    assert digest(source) == source_hash
    print("synthetic strokes: zero offset, HDR/alpha/selection skips, coverage boundaries and hashes verified")


def verify_failures(binary, folder, source, shape):
    invalid = (
        ("no-points", 18, 16, 3, .5, 1, ()),
        ("odd-coordinates", 18, 16, 3, .5, 1, ((1, 2, 3),)),
        ("fractional-source-x", "1.5", 16, 3, .5, 1, ((12, 16),)),
        ("fractional-source-y", 18, "2.5", 3, .5, 1, ((12, 16),)),
        ("fractional-point", 18, 16, 3, .5, 1, (("1.5", 16),)),
        ("nan-point", 18, 16, 3, .5, 1, (("nan", 16),)),
        ("infinite-point", 18, 16, 3, .5, 1, ((12, "inf"),)),
        ("radius-zero", 18, 16, 0, .5, 1, ((12, 16),)),
        ("radius-negative", 18, 16, -1, .5, 1, ((12, 16),)),
        ("radius-high", 18, 16, 250.0001, .5, 1, ((12, 16),)),
        ("radius-nan", 18, 16, "nan", .5, 1, ((12, 16),)),
        ("radius-infinite", 18, 16, "inf", .5, 1, ((12, 16),)),
        ("radius-text", 18, 16, "wide", .5, 1, ((12, 16),)),
        ("hardness-negative", 18, 16, 3, -.01, 1, ((12, 16),)),
        ("hardness-high", 18, 16, 3, 1.01, 1, ((12, 16),)),
        ("hardness-nan", 18, 16, 3, "nan", 1, ((12, 16),)),
        ("hardness-infinite", 18, 16, 3, "inf", 1, ((12, 16),)),
        ("opacity-zero", 18, 16, 3, .5, 0, ((12, 16),)),
        ("opacity-negative", 18, 16, 3, .5, -.1, ((12, 16),)),
        ("opacity-high", 18, 16, 3, .5, 1.01, ((12, 16),)),
        ("opacity-nan", 18, 16, 3, .5, "nan", ((12, 16),)),
        ("opacity-infinite", 18, 16, 3, .5, "inf", ((12, 16),)),
    )
    for name, sx, sy, radius, hardness, opacity, points in invalid:
        require_failure(binary, folder / f"invalid-{name}.darkroom", source,
                        sx, sy, radius, hardness, opacity, points)
    print(f"malformed arguments: {len(invalid)} cases rejected atomically")

    require_failure(binary, folder / "missing-input.darkroom", folder / "absent.darkroom",
                    18, 16, 3, .5, 1, ((12, 16),))
    malformed = folder / "malformed.darkroom"
    malformed.write_bytes(b"not a darkroom project\x00\xff")
    require_failure(binary, folder / "malformed-input.darkroom", malformed,
                    18, 16, 3, .5, 1, ((12, 16),))
    truncated = folder / "truncated.darkroom"
    truncated.write_bytes(source.read_bytes()[:len(source.read_bytes()) // 2])
    require_failure(binary, folder / "truncated-input.darkroom", truncated,
                    18, 16, 3, .5, 1, ((12, 16),))
    require_failure(binary, folder / "missing-parent" / "no-output.darkroom", source,
                    18, 16, 3, .5, 1, ((12, 16),))
    print("missing/malformed/truncated inputs and unwritable output rejected without artifacts")

    sentinel = folder / "no-clobber.darkroom"
    sentinel.write_bytes(source.read_bytes())
    sentinel_hash = digest(sentinel)
    result = invoke(binary, sentinel, source, 18, 16, 3, .5, 1, ((12, 16),))
    assert result.returncode != 0, "stamp overwrote an existing output"
    assert digest(sentinel) == sentinel_hash, "stamp changed an existing output"
    source_hash = digest(source)
    result = invoke(binary, source, source, 18, 16, 3, .5, 1, ((12, 16),))
    assert result.returncode != 0, "stamp accepted its input as output"
    assert digest(source) == source_hash, "stamp changed its input through OUT==IN"
    print("no-clobber: existing output and OUT==IN rejected; source hash preserved")


def project_shape(path):
    header = project_header(path)
    magic, version, width, height, active, count, selected = struct.unpack("<8s5IB", header)
    assert magic == b"DRKDOC01" and version in (2, 3)
    assert width > 0 and height > 0 and active < count
    return height, width


def verify_real(binary, kind, path, folder):
    asset_hash = digest(path)
    if kind == "photo":
        source = run_setup(binary, "convert", folder / "real-photo-input.darkroom", path)
    else:
        source = current_fixture(binary, path, folder / 'stamp-migrated.darkroom')
    shape = project_shape(source)
    height, width = shape
    layers, active, selection = project(source)
    image = layers[active][0]
    assert len(layers) >= 1 and active < len(layers)
    alpha = image[:, 3].reshape(shape)
    partial = np.argwhere((alpha > 0) & (alpha < 1))
    visible = np.argwhere(alpha > 0)
    candidates = partial if len(partial) else visible
    assert len(candidates), "real active layer has no paintable source pixel"
    row, column = candidates[len(candidates) // 2]
    sy, sx = int(row), int(column)
    dx = 24 if sx + 24 < width else -24
    dy = -17 if sy >= 17 else 17
    points = ((sx + dx, sy + dy), (sx + dx // 2, sy + dy // 2))
    check_stamp(binary, folder, source, shape, f"real-{kind}", sx, sy,
                3, .65, .55, points)
    assert digest(path) == asset_hash, f"real asset changed: {path}"
    print(f"real {kind}: {width}x{height}, source=({sx},{sy}), partial_alpha={len(partial)}; hash preserved")


def select_real(args):
    if args.real == "none":
        return None
    if args.real == "m13":
        assert args.m13.is_file(), f"M13 project not found: {args.m13}"
        return "m13", args.m13
    if args.real == "photo":
        assert args.photo.is_file(), f"photo not found: {args.photo}"
        return "photo", args.photo
    if args.m13.is_file():
        return "m13", args.m13
    if args.photo.is_file():
        return "photo", args.photo
    return None


def verify(binary, real, folder):
    self_test_oracle()
    source, shape = synthetic_source(binary, folder)
    verify_synthetic(binary, folder, source, shape)
    verify_failures(binary, folder, source, shape)
    if real is None:
        print("real asset: none found; synthetic coverage only")
    else:
        kind, path = real
        verify_real(binary, kind, path, folder)
    print("Stamp strokes, raw hidden colors, soft selections, atomic failures and determinism verified.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--m13", type=Path, default=ROOT / "dist/examples/m13-stars/m13-stack.darkroom")
    parser.add_argument("--photo", type=Path, default=ROOT / "assets/nocturne.jpg")
    parser.add_argument("--real", choices=("auto", "m13", "photo", "none"), default="auto")
    args = parser.parse_args()
    if not args.binary.is_file():
        parser.error(f"binary not found: {args.binary}")
    real = select_real(args)
    with TemporaryDirectory(prefix="darkroom-stamp-") as temporary:
        verify(args.binary.resolve(), real, Path(temporary))

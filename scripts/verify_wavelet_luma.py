"""Check six-band luminance wavelets against an independent float64 model."""
import argparse
from hashlib import sha256
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits


KERNEL = np.array([1, 4, 6, 4, 1], dtype=np.float64) / 16
DILATIONS = (1, 2, 4, 8, 16, 32)
SAMPLE_LIMIT = 65536
GAINS = (0.45, 0.65, 0.48, 0.22, 0.10, 0.0)
NOISES = (1.7, 1.2, 0.8, 0.5, 0.3, 0.0)
LUNAR_GAINS = (0.45, 0.65, 0.48, 0.22, 0.10, 0.0)
FIRST_BAND_ONLY_GAINS = (0.0,) * 6
FIRST_BAND_ONLY_NOISES = (1.0, 0.0, 0.0, 0.0, 0.0, 0.0)
FIRST_BAND_ONLY_GUARD = 0.0


def read_fits(path):
    with fits.open(path, memmap=False) as hdus:
        hdus.verify("exception")
        data = hdus[0].data.astype(np.float64)
    assert data.ndim in (2, 3) and np.isfinite(data).all()
    if data.ndim == 2:
        rgb = np.repeat(data[None], 3, axis=0)
        alpha = np.ones_like(data)
    else:
        assert data.shape[0] in (1, 3, 4)
        rgb = data[:3] if data.shape[0] >= 3 else np.repeat(data, 3, axis=0)
        alpha = data[3] if data.shape[0] == 4 else np.ones_like(data[0])
    return np.concatenate((rgb, alpha[None]), axis=0)


def digest(path):
    return sha256(path.read_bytes()).digest()


def smooth(plane, dilation):
    """Separable B3 a-trous smoothing with edge replication."""
    height, width = plane.shape
    padded = np.pad(plane, ((0, 0), (2 * dilation, 2 * dilation)), mode="edge")
    horizontal = sum(
        weight * padded[:, index * dilation:index * dilation + width]
        for index, weight in enumerate(KERNEL)
    )
    padded = np.pad(horizontal, ((2 * dilation, 2 * dilation), (0, 0)), mode="edge")
    return sum(
        weight * padded[index * dilation:index * dilation + height, :]
        for index, weight in enumerate(KERNEL)
    )


def lower_median(values):
    values = np.asarray(values, dtype=np.float64)
    assert values.size
    return np.partition(values, (values.size - 1) // 2)[(values.size - 1) // 2]


def noise_threshold(detail, visible, multiplier):
    if multiplier == 0:
        return 0.0
    pool = detail[visible]
    assert pool.size
    if pool.size > SAMPLE_LIMIT:
        indices = np.linspace(0, pool.size - 1, SAMPLE_LIMIT, dtype=np.int64)
        pool = pool[indices]
    center = lower_median(pool)
    return multiplier * 1.4826 * lower_median(np.abs(pool - center))


def straight(premultiplied, alpha):
    return np.divide(
        premultiplied, alpha, out=np.zeros_like(premultiplied), where=alpha > 0
    )


def local_range(luminance, visible):
    height, width = luminance.shape
    low = np.full_like(luminance, np.inf)
    high = np.full_like(luminance, -np.inf)
    values = np.pad(luminance, 1, mode="edge")
    masks = np.pad(visible, 1, constant_values=False)
    for dy in range(3):
        for dx in range(3):
            samples = values[dy:dy + height, dx:dx + width]
            mask = masks[dy:dy + height, dx:dx + width]
            low = np.where(mask, np.minimum(low, samples), low)
            high = np.where(mask, np.maximum(high, samples), high)
    low[~np.isfinite(low)] = 0
    high[~np.isfinite(high)] = 0
    return low, high


def guard_luminance(luminance, visible, candidate, guard):
    assert 0 <= guard <= 1
    low, high = local_range(luminance, visible)
    clamped = np.clip(candidate, low, high)
    return (1 - guard) * candidate + guard * clamped


def luminance(rgb):
    return 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]


def reference(image, gains, noises, guard):
    assert image.shape[0] == 4 and len(gains) == len(noises) == 6
    alpha = image[3]
    visible = alpha > 0
    original_y = luminance(image[:3])
    premultiplied = original_y * alpha
    smoothed_alpha = alpha.copy()
    delta = np.zeros_like(original_y)
    for dilation, gain, noise in zip(DILATIONS, gains, noises):
        coarse_premultiplied = smooth(premultiplied, dilation)
        coarse_alpha = smooth(smoothed_alpha, dilation)
        fine_y = straight(premultiplied, smoothed_alpha)
        coarse_y = straight(coarse_premultiplied, coarse_alpha)
        detail = fine_y - coarse_y
        threshold = noise_threshold(detail, visible, noise)
        softened = np.sign(detail) * np.maximum(np.abs(detail) - threshold, 0)
        delta += (1 + gain) * softened - detail
        premultiplied, smoothed_alpha = coarse_premultiplied, coarse_alpha
    filtered_y = guard_luminance(original_y, visible, original_y + delta, guard)
    result = image.copy()
    result[:3] += (filtered_y - original_y)[None]
    return result


def first_band_detail(luminance_plane, alpha):
    coarse = straight(smooth(luminance_plane * alpha, 1), smooth(alpha, 1))
    return luminance_plane - coarse


def full_population_first_band_reference(image):
    """Soft-threshold only dilation 1 using every visible detail sample."""
    alpha = image[3]
    visible = alpha > 0
    original_y = luminance(image[:3])
    detail = first_band_detail(original_y, alpha)
    pool = detail[visible]
    center = lower_median(pool)
    threshold = 1.4826 * lower_median(np.abs(pool - center))
    softened = np.sign(detail) * np.maximum(np.abs(detail) - threshold, 0)
    result = image.copy()
    result[:3] += (softened - detail)[None]
    return result, threshold


def tiny_field():
    height, width = 48, 64
    y, x = np.mgrid[:height, :width]
    rng = np.random.default_rng(20261227)
    red = 0.18 + 0.004 * x + 0.002 * y + rng.normal(0, 0.025, (height, width))
    green = 0.11 + 0.001 * x + 0.006 * y + rng.normal(0, 0.020, (height, width))
    blue = 0.07 + 0.008 * y + rng.normal(0, 0.030, (height, width))
    red[10:18, 12:24] += 18 * np.exp(-((x[10:18, 12:24] - 17) ** 2 +
                                     (y[10:18, 12:24] - 13) ** 2) / 10)
    green[27:35, 39:51] += 9 * np.exp(-((x[27:35, 39:51] - 44) ** 2 +
                                       (y[27:35, 39:51] - 30) ** 2) / 14)
    blue[18:26, 27:35] += 24 * np.exp(-((x[18:26, 27:35] - 30) ** 2 +
                                       (y[18:26, 27:35] - 21) ** 2) / 8)
    red[36, 7] += 120
    green[36, 7] += 35
    blue[36, 7] += 8
    alpha = np.ones((height, width))
    alpha[:7, :] = 0
    alpha[8:16, 8:20] = 0.35
    alpha[30:39, 44:57] = 0
    alpha[20:27, 3:11] = 0.65
    return np.stack((red, green, blue, alpha)).astype(np.float32)


def large_level_field():
    """Deterministic four-level field with fine texture and no transparent border."""
    height, width = 257, 263
    y, x = np.mgrid[:height, :width]
    levels = np.array([0.08, 0.24, 0.46, 0.72])
    base = levels[((x // 66) + 2 * (y // 86)).clip(0, 3)]
    texture = 0.035 * np.sin(2 * np.pi * x / 17) + 0.025 * np.cos(2 * np.pi * y / 13)
    rng = np.random.default_rng(20261227)
    red = base + texture + rng.normal(0, 0.012, (height, width))
    green = 0.8 * base + 0.6 * texture + rng.normal(0, 0.010, (height, width))
    blue = 0.5 * base + 0.4 * texture + rng.normal(0, 0.008, (height, width))
    alpha = np.ones((height, width))
    return np.stack((red, green, blue, alpha)).astype(np.float32)


def self_test():
    plane = np.array([[1, 2, 4], [8, 16, 32], [64, 128, 256]], dtype=np.float64)
    dilation = 2
    expected = np.empty_like(plane)
    for y in range(plane.shape[0]):
        for x in range(plane.shape[1]):
            expected[y, x] = sum(
                wy * wx * plane[min(max(y + (ky - 2) * dilation, 0), plane.shape[0] - 1),
                                min(max(x + (kx - 2) * dilation, 0), plane.shape[1] - 1)]
                for ky, wy in enumerate(KERNEL)
                for kx, wx in enumerate(KERNEL)
            )
    np.testing.assert_allclose(smooth(plane, dilation), expected, rtol=0, atol=1e-15)
    assert lower_median(np.array([4, 0, 2, 100])) == 2
    detail = np.array([[0, 2, 4, 100]], dtype=np.float64)
    np.testing.assert_allclose(
        noise_threshold(detail, np.ones_like(detail, dtype=bool), 1),
        2 * 1.4826, rtol=0, atol=1e-15,
    )
    original_y = np.array([[1, 2, 3]], dtype=np.float64)
    candidate = np.array([[-2, 2, 6]], dtype=np.float64)
    np.testing.assert_allclose(
        guard_luminance(original_y, np.ones_like(original_y, dtype=bool), candidate, 0.25),
        [[-1.25, 2, 5.25]], rtol=0, atol=1e-15,
    )
    alpha = np.array([[0, 0.25, 1], [0.5, 0.75, 1]], dtype=np.float64)
    color = np.array([2.0, 1.0, 0.5])[:, None, None]
    constant_y = np.concatenate((np.broadcast_to(color, (3, *alpha.shape)), alpha[None]))
    constant_result = reference(constant_y, GAINS, (0,) * 6, 0.5)
    constant_visible = constant_y[3] > 0
    np.testing.assert_allclose(constant_result[:3, constant_visible],
                               constant_y[:3, constant_visible], rtol=0, atol=1e-14)
    np.testing.assert_array_equal(constant_result[3], constant_y[3])
    rng = np.random.default_rng(71)
    varying = rng.uniform(0.01, 4, (4, 5, 7))
    varying[3] = rng.uniform(0, 1, (5, 7))
    varying[3, 0, 0] = 0
    np.testing.assert_allclose(reference(varying, (0,) * 6, (0,) * 6, 1), varying,
                               rtol=0, atol=1e-14)


def evaluate(binary, folder, source, label, gains, noises, guard, require_hdr=False):
    source_hash = digest(source)
    image = read_fits(source)
    expected = reference(image, gains, noises, guard)
    target = folder / (label + "-wavelet.fits")
    command = [str(binary), "wavelet-luma", str(target), str(source),
               ",".join(map(str, gains)), ",".join(map(str, noises)), str(guard)]
    completed = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if completed.returncode:
        raise AssertionError(
            f"wavelet-luma failed ({completed.returncode}): {' '.join(command)}\n"
            f"{completed.stderr or completed.stdout}"
        )
    actual = read_fits(target)
    assert actual.shape == image.shape
    visible = image[3] > 0
    np.testing.assert_array_equal(actual[3], image[3])
    np.testing.assert_allclose(actual[:3, visible], expected[:3, visible],
                               rtol=2e-5, atol=2e-5)
    source_y = luminance(image[:3])
    actual_y = luminance(actual[:3])
    np.testing.assert_allclose(
        actual[:3, visible] - actual_y[visible],
        image[:3, visible] - source_y[visible], rtol=2e-5, atol=2e-5,
    )
    if guard == 1:
        low, high = local_range(source_y, visible)
        tolerance = 2e-5 * max(1.0, float(np.max(np.abs(source_y[visible]))))
        assert np.all(actual_y[visible] >= low[visible] - tolerance)
        assert np.all(actual_y[visible] <= high[visible] + tolerance)
    if require_hdr:
        assert expected[:3, visible].max() > 1 and actual[:3, visible].max() > 1
    assert digest(source) == source_hash
    error = float(np.max(np.abs(actual[:3, visible] - expected[:3, visible])))
    print(f"{label}: {actual.shape[1]}x{actual.shape[2]}, visible={visible.sum()}, "
          f"max_abs_error={error:.3g}, peak={actual[:3, visible].max():.6g}")


def evaluate_large_noise(binary, folder, source, label):
    source_hash = digest(source)
    image = read_fits(source)
    visible = image[3] > 0
    assert visible.sum() > SAMPLE_LIMIT
    expected, threshold = full_population_first_band_reference(image)
    assert threshold > 0
    target = folder / (label + "-first-band-noise.fits")
    command = [str(binary), "wavelet-luma", str(target), str(source),
               ",".join(map(str, FIRST_BAND_ONLY_GAINS)),
               ",".join(map(str, FIRST_BAND_ONLY_NOISES)),
               str(FIRST_BAND_ONLY_GUARD)]
    completed = subprocess.run(command, capture_output=True, text=True, timeout=120)
    if completed.returncode:
        raise AssertionError(
            f"wavelet-luma failed ({completed.returncode}): {' '.join(command)}\n"
            f"{completed.stderr or completed.stdout}"
        )
    actual = read_fits(target)
    assert actual.shape == image.shape
    np.testing.assert_array_equal(actual[3], image[3])
    source_y = luminance(image[:3])
    actual_y = luminance(actual[:3])
    source_detail = first_band_detail(source_y, image[3])
    actual_detail = first_band_detail(actual_y, image[3])
    source_rms = float(np.sqrt(np.mean(source_detail[visible] ** 2)))
    actual_rms = float(np.sqrt(np.mean(actual_detail[visible] ** 2)))
    delta_rms = float(np.sqrt(np.mean((actual_y[visible] - source_y[visible]) ** 2)))
    error = float(np.max(np.abs(actual[:3, visible] - expected[:3, visible])))
    chroma_error = float(np.max(np.abs(
        actual[:3, visible] - actual_y[visible]
        - (image[:3, visible] - source_y[visible])
    )))
    # A bounded visible sample can shift the MAD slightly. Allow 5% of the
    # full-population threshold without depending on any particular indices.
    tolerance = max(2e-5, 0.05 * threshold)
    observations = (
        f"{label}: visible={visible.sum()}, threshold={threshold:.6g}, "
        f"max_abs_error={error:.6g}, tolerance={tolerance:.6g}, "
        f"detail_rms={source_rms:.6g}->{actual_rms:.6g}, delta_rms={delta_rms:.6g}"
    )
    assert error <= tolerance, (
        f"large first-band shrinkage oracle mismatch: {observations}"
    )
    assert chroma_error <= tolerance, (
        f"large first-band chroma mismatch: error={chroma_error:.6g}, "
        f"tolerance={tolerance:.6g}; {observations}"
    )
    assert actual_rms < 0.95 * source_rms, (
        f"large first-band detail was not reduced: {observations}"
    )
    assert digest(source) == source_hash
    print(f"{observations}, chroma_error={chroma_error:.3g}")


def verify_large_noise(binary, lunar, folder):
    source = folder / "large-level-field.fits"
    fits.writeto(source, large_level_field())
    evaluate_large_noise(binary, folder, source, "large-level-field")
    if lunar is not None:
        evaluate_large_noise(binary, folder, lunar, "lunar-first-band-noise")


def verify(binary, lunar, folder):
    self_test()
    print("reference self-test: ok")
    source = folder / "tiny-color-hdr.fits"
    fits.writeto(source, tiny_field())
    evaluate(binary, folder, source, "tiny-color-hdr", GAINS, NOISES, 1.0,
             require_hdr=True)
    if lunar is not None:
        evaluate(binary, folder, lunar, "lunar", LUNAR_GAINS, (0,) * 6, 1.0)
    verify_large_noise(binary, lunar, folder)
    print("wavelet-luma: oracle, HDR, chroma, alpha, guard and large first-band shrinkage verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--lunar", type=Path,
                        help="optional lunar-stack.fits; also exercises large first-band denoising")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="darkroom-wavelet-luma-") as temporary:
        verify(args.binary.resolve(), args.lunar, Path(temporary))

"""Check a release binary with the Astropy tutorial data, without modifying inputs."""
import argparse
from hashlib import sha256
from pathlib import Path
from statistics import median
import struct
import subprocess
from tempfile import TemporaryDirectory

from astropy.io import fits
import numpy as np
import tifffile

ROOT = Path(__file__).resolve().parents[1]


def image_data(path):
    with fits.open(path, memmap=False) as hdus:
        hdus.verify('exception')
        return hdus[0].data.copy()


def png16(path, size):
    with path.open('rb') as stream:
        header = stream.read(26)
    assert header[:8] == b'\x89PNG\r\n\x1a\n'
    assert struct.unpack('>IIBB', header[16:]) == (*size, 16, 6)


def digest(path):
    return sha256(path.read_bytes()).digest()


def maximum_coverage_rect(alpha):
    """Independent row-pair search; the editor uses a column-height stack."""
    height, width = alpha.shape
    missing = np.zeros((height + 1, width), dtype=np.int32)
    np.cumsum(alpha != 1.0, axis=0, dtype=np.int32, out=missing[1:])
    best = (0, 0, 0, 0)
    rectangle = None
    for top in range(height):
        if (height - top) * width < best[0]:
            break
        for end in range(height, top, -1):
            rows = end - top
            if rows * width < best[0]:
                break
            valid = missing[end] == missing[top]
            edges = np.flatnonzero(np.diff(np.r_[False, valid, False]))
            for left, right in edges.reshape(-1, 2):
                cols = int(right - left)
                score = (rows * cols, -top, -int(left), cols)
                if score > best:
                    best = score
                    rectangle = (top, int(left), rows, cols)
    return rectangle


def verify(binary, sources, out):
    def run(*args):
        subprocess.run([binary, *args], check=True, cwd=ROOT, timeout=120)

    inputs = [sources / f'M13_blue_{n:04d}.fits' for n in range(1, 6)]
    horse = sources / 'HorseHead.fits'
    originals = {p: digest(p) for p in [horse, *inputs]}
    run('convert', out / 'roundtrip.fits', horse)
    original = image_data(horse)
    converted = image_data(out / 'roundtrip.fits')
    np.testing.assert_array_equal(original, converted)
    print('Horsehead: maximum absolute sample error', float(np.max(np.abs(converted - original))))
    run('stack', out / 'm13.fits', 'stars', 'sigma', '1', *inputs)
    # A full-frame star registration has nonuniform coverage. Opaque mono
    # exports are 2D; a partially covered one needs the fourth FITS plane.
    planes = image_data(out / 'm13.fits')
    assert planes.shape == (4, 1040, 1392) and np.isfinite(planes).all()
    result, green, blue, coverage = planes
    np.testing.assert_array_equal(result, green)
    np.testing.assert_array_equal(result, blue)
    np.testing.assert_allclose(coverage.min(), 4 / 5, rtol=0, atol=1e-7)
    assert coverage.max() == 1.0
    assert np.any((coverage > coverage.min()) & (coverage < 1.0))
    np.testing.assert_array_equal(coverage[80:-80, 80:-80], 1.0)
    assert result.shape == (1040, 1392) and np.isfinite(result).all()
    assert result.dtype.kind == 'f' and result.dtype.itemsize == 4
    # Compare the entire layered result to an independent invocation, not
    # just a center patch where the original frames cannot bleed through.
    run('stack', out / 'm13.darkroom', 'stars', 'sigma', '1', *inputs)
    run('convert', out / 'stack-reopened.fits', out / 'm13.darkroom')
    assert digest(out / 'stack-reopened.fits') == digest(out / 'm13.fits')
    run('trim', out / 'crop.fits', out / 'm13.fits')
    run('trim', out / 'crop.darkroom', out / 'm13.darkroom')
    run('convert', out / 'crop-reopened.fits', out / 'crop.darkroom')
    assert digest(out / 'crop-reopened.fits') == digest(out / 'crop.fits')
    cropped = image_data(out / 'crop.fits')
    assert cropped.ndim == 2 and np.isfinite(cropped).all() and cropped.dtype == result.dtype
    bounds = maximum_coverage_rect(coverage)
    assert bounds is not None, 'no fully covered crop for M13'
    y, x, h, w = bounds
    assert cropped.shape == (h, w)
    np.testing.assert_array_equal(coverage[y:y+h, x:x+w], 1.0)
    np.testing.assert_array_equal(cropped, result[y:y+h, x:x+w])
    run('levels', out / 'cropped.png', out / 'crop.fits')
    png16(out / 'cropped.png', (w, h))
    partial = int((coverage < 1.0).sum())
    print(f'M13: {partial} partial pixels; RGBA and {w}x{h} crop at ({x}, {y}) reopen byte-exact')
    sky = np.s_[40:200, 40:200]
    before = median(float(image_data(p)[sky].std()) for p in inputs)
    after = float(result[sky].std())
    print(f'M13: background patch standard deviation {before:.3f} -> {after:.3f}')
    assert 0 < after < before and result.max() > np.median(result) + 4 * after
    run('levels', out / 'm13.png', out / 'm13.fits')
    png16(out / 'm13.png', (1392, 1040))
    run('levels', out / 'horsehead.png', horse)
    png16(out / 'horsehead.png', (891, 893))
    run('wavelets', out / 'sharpened.tif', out / 'horsehead.png', '0.45,0.65,0.48,0.22,0.1,0', '0.003')
    sharp = tifffile.imread(out / 'sharpened.tif')
    assert sharp.shape == (893, 891, 4) and sharp.dtype == np.uint16
    assert sharp[..., 0].std() > 0 and (sharp[..., 3] == 65535).all()
    run('align', out / 'registered.darkroom', 'stars', *inputs)
    run('convert', out / 'reopened.fits', out / 'registered.darkroom')
    reopened = image_data(out / 'reopened.fits')
    assert reopened.shape[-2:] == result.shape and np.isfinite(reopened).all()
    for source, expected in originals.items():
        assert digest(source) == expected, source
    print('Six original files unchanged. Project reopen and high-bit-depth output OK.')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('sources', type=Path, help='Directory containing the six original FITS inputs')
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/euv-darkroom')
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-check-') as folder:
        verify(args.binary.resolve(), args.sources.resolve(), Path(folder))


if __name__ == '__main__':
    main()

"""Numerically verify Bayer SER import and related Darkroom CLI operations.

Use NumPy, astropy and tifffile. All fixtures are synthetic, deterministic,
and confined to a TemporaryDirectory under TMPDIR.
"""
import argparse
from hashlib import sha256
from itertools import product
import os
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

from astropy.io import fits
import numpy as np
import tifffile

ROOT = Path(__file__).resolve().parents[1]
SIZE = 6
TILES = {
    8: [[0, 1], [1, 2]],  # RGGB
    9: [[1, 0], [2, 1]],  # GRBG
    10: [[1, 2], [0, 1]],  # GBRG
    11: [[2, 1], [1, 0]],  # BGGR
}
LEVELS = {
    12: [[0x013, 0x0A5, 0x057], [0x123, 0x9AB, 0x456],
         [0x087, 0x312, 0x6CD], [0x2A1, 0x54E, 0xB39]],
    16: [[0x0123, 0xABCD, 0x4567], [0x1357, 0x9BDF, 0x2468],
         [0x0F1E, 0x8642, 0x5A3C], [0x2468, 0xACE1, 0x37B9]],
}


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


def run(binary, *args):
    result = subprocess.run(
        [str(binary), *map(str, args)], cwd=ROOT, text=True,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60,
    )
    if result.returncode:
        raise AssertionError(
            f"Command failed ({result.returncode}): {binary} {' '.join(map(str, args))}\n"
            f"{result.stdout}{result.stderr}"
        )
    return result.stdout + result.stderr


def fits_data(path):
    with fits.open(path, memmap=False) as hdus:
        hdus.verify('exception')
        data = hdus[0].data.copy()
    assert data.dtype.kind == 'f' and data.dtype.itemsize == 4, data.dtype
    assert np.isfinite(data).all()
    return data


def check_fits(path, expected):
    actual = fits_data(path)
    assert actual.shape == expected.shape, (actual.shape, expected.shape)
    np.testing.assert_allclose(actual, expected, rtol=0, atol=2e-6)


def make_ser(path, color, depth, little, timestamps, mode):
    """Write known CFA samples and independently reconstruct local color values."""
    levels = np.array(LEVELS[depth], dtype=np.uint16)
    tile = np.array(TILES[color])
    mask = tile[np.arange(SIZE)[:, None] % 2, np.arange(SIZE)[None, :] % 2]
    flag = int(little) if mode == 'spec' else int(not little)
    header = struct.pack('<14s7I', b'LUCAM-RECORDER', 0, color, flag,
                         SIZE, SIZE, depth, len(levels))
    payload = bytearray(header.ljust(178, b'\0'))
    expected = []
    for frame_levels in levels:
        samples = frame_levels[mask] + np.arange(SIZE * SIZE, dtype=np.uint16).reshape(SIZE, SIZE)
        dtype = '<u2' if depth > 8 else 'u1'
        payload.extend(samples.astype(dtype if little else dtype.replace('<', '>')).tobytes())
        planes = np.empty((3, SIZE, SIZE), dtype=np.float64)
        for channel in range(3):
            for y in range(SIZE):
                for x in range(SIZE):
                    neighbours = samples[max(0, y - 1):y + 2, max(0, x - 1):x + 2]
                    selected = mask[max(0, y - 1):y + 2, max(0, x - 1):x + 2] == channel
                    if mask[y, x] == channel:
                        # A sensor's measured channel is retained, including corners.
                        planes[channel, y, x] = samples[y, x]
                    else:
                        planes[channel, y, x] = neighbours[selected].mean()
        expected.append(planes / ((1 << depth) - 1))
    if timestamps:
        for index in range(len(levels)):
            payload.extend(struct.pack('<Q', 1_700_000_000 + index * 1_000_003))
    Path(path).write_bytes(payload)
    return np.array(expected)


def ordinary_ser(path):
    """One interleaved RGB SER frame with asymmetric channel levels."""
    planes = np.array([
        [[11, 41, 71, 101, 131, 161], [21, 51, 81, 111, 141, 171],
         [31, 61, 91, 121, 151, 181], [41, 71, 101, 131, 161, 191],
         [51, 81, 111, 141, 171, 201], [61, 91, 121, 151, 181, 211]],
        [[223, 199, 175, 151, 127, 103], [213, 189, 165, 141, 117, 93],
         [203, 179, 155, 131, 107, 83], [193, 169, 145, 121, 97, 73],
         [183, 159, 135, 111, 87, 63], [173, 149, 125, 101, 77, 53]],
        [[67, 109, 137, 179, 211, 239], [73, 115, 143, 185, 217, 245],
         [79, 121, 149, 191, 223, 249], [85, 127, 155, 197, 229, 255],
         [91, 133, 161, 203, 235, 253], [97, 139, 167, 209, 241, 247]],
    ], dtype=np.uint16)
    header = struct.pack('<14s7I', b'LUCAM-RECORDER', 0, 100, 1,
                         SIZE, SIZE, 16, 1)
    Path(path).write_bytes(header.ljust(178, b'\0') +
                           np.moveaxis(planes, 0, -1).astype('<u2').tobytes() +
                           struct.pack('<Q', 1_700_000_000))
    return planes.astype(np.float32) / 65535


def disk_frame(size=64):
    yy, xx = np.mgrid[:size, :size]
    radius = np.hypot(xx - size / 2 + 0.5, yy - size / 2 + 0.5)
    angle = np.arctan2(yy - size / 2 + 0.5, xx - size / 2 + 0.5)
    edge = 12 + 1.5 * np.sin(3 * angle)
    disk = radius < edge
    texture = 0.75 + 0.2 * np.cos(radius * 0.8) * disk
    image = np.empty((size, size, 3), dtype=np.float64)
    image[..., 0] = np.where(disk, 0.75 * texture, 0.008)
    image[..., 1] = np.where(disk, 0.30 * texture, 0.010)
    image[..., 2] = np.where(disk, 0.12 * texture, 0.015)
    image += 0.002 * np.sin(xx * 1.7 + yy * 0.9)[..., None]
    return image.astype(np.float32)


def write_disk_fits(path, image):
    fits.PrimaryHDU(np.moveaxis(image, -1, 0).astype('>f4')).writeto(path, overwrite=True)


def check_processing(binary, folder, protected):
    """Exercise the pre-existing layers/align/wavelets paths and no-clobber rule."""
    base = disk_frame()
    paths = []
    for index, (dx, dy) in enumerate([(-2, 1), (0, -1), (2, 0), (1, 2)]):
        path = folder / f'disk_{index}.fits'
        write_disk_fits(path, np.roll(base, (dy, dx), axis=(0, 1)))
        paths.append(path)
        protected[path] = digest(path)
    source = folder / 'disk.fits'
    write_disk_fits(source, base)
    protected[source] = digest(source)
    project = folder / 'input.darkroom'
    run(binary, 'layers', project, *paths)
    registered = folder / 'registered.darkroom'
    run(binary, 'align', registered, 'planet', project)
    reopened = folder / 'registered.fits'
    run(binary, 'convert', reopened, registered)
    aligned = fits_data(reopened)
    assert aligned.shape == (3, 64, 64)
    assert min(float(aligned[c].std()) for c in range(3)) > 0.01

    sharp = folder / 'wavelets.tif'
    control = folder / 'wavelets-control.tif'
    run(binary, 'wavelets', sharp, source, '0.4,0.3,0.2,0,0,0', '0.001')
    run(binary, 'wavelets', control, source, '0,0,0,0,0,0', '0.001')
    filtered = tifffile.imread(sharp)
    identity = tifffile.imread(control)
    assert filtered.shape == identity.shape == (64, 64, 4)
    assert filtered.dtype == identity.dtype == np.uint16
    assert np.isfinite(filtered).all() and (filtered[..., 3] == 65535).all()
    assert (filtered[..., :3].std(axis=(0, 1)) > 100).all()
    assert not np.array_equal(filtered, identity), 'wavelet gains had no effect'
    protected[project] = digest(project)
    print('align: finite 64x64 RGB project; wavelets: non-trivial 16-bit RGBA output')
    return source, project


def check_no_clobber(binary, fixture, existing_fits, project):
    for operation, output in [('ser', existing_fits), ('ser-stack', project)]:
        before = digest(output)
        args = [operation, output, fixture, 1, 1 if operation == 'ser' else 4]
        args += ['spec'] if operation == 'ser' else ['spec', 'none', 'mean', '1.0']
        result = subprocess.run([str(binary), *map(str, args)], cwd=ROOT, text=True,
                                stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
        assert result.returncode != 0, f'{operation} overwrote {output}'
        assert digest(output) == before, f'{operation} clobbered {output}'
    print('no-clobber: ser and ser-stack reject existing outputs')


def verify(binary, folder):
    protected = {}
    ordinary = folder / 'ordinary.ser'
    expected = ordinary_ser(ordinary)
    protected[ordinary] = digest(ordinary)
    baseline = folder / 'ordinary.fits'
    run(binary, 'convert', baseline, ordinary)
    check_fits(baseline, expected)
    print('baseline: ordinary single-frame RGB SER convert matches planar channel levels')

    fixtures = []
    for color, depth, little, mode in product(
            range(8, 12), (12, 16), (True, False), ('spec', 'siril')):
        endian = 1 if little else 0
        order = 'le' if little else 'be'
        fixture = folder / f'bayer{color}-{depth}-{order}-{mode}.ser'
        timestamps = (color + depth + endian) % 2 == 0
        expected = make_ser(fixture, color, depth, little, timestamps, mode)
        protected[fixture] = digest(fixture)
        fixtures.append((fixture, expected, mode))

    for fixture, frames, mode in fixtures:
        for first, last in ((1, 1), (2, 3), (4, 4), (1, 4)):
            suffix = 'fits' if first == last else 'darkroom'
            output = folder / f'{fixture.stem}-{first}-{last}.{suffix}'
            run(binary, 'ser', output, fixture, first, last, mode)
            expected = frames[first - 1:last]
            if first == last:
                check_fits(output, expected[0])
            else:
                mean = output.with_suffix('.fits')
                run(binary, 'stack', mean, 'none', 'mean', '1.0', output)
                check_fits(mean, expected.mean(axis=0, dtype=np.float64))
        for first, last in ((1, 1), (2, 3), (4, 4), (1, 4)):
            stacked = folder / f'{fixture.stem}-stack-{first}-{last}.darkroom'
            if first == last:
                result = subprocess.run([str(binary), 'ser-stack', str(stacked), str(fixture),
                                         str(first), str(last), mode, 'none', 'mean', '1.0'],
                                        cwd=ROOT, text=True, capture_output=True, timeout=60)
                assert result.returncode != 0 and not stacked.exists(), 'single-frame stack accepted'
                continue
            run(binary, 'ser-stack', stacked, fixture, first, last, mode,
                'none', 'mean', '1.0')
            reopened = stacked.with_suffix('.fits')
            run(binary, 'convert', reopened, stacked)
            check_fits(reopened, frames[first - 1:last].mean(axis=0, dtype=np.float64))
    print(f'SER: {len(fixtures)} fixtures, {len(fixtures) * 4} inclusive windows, '
          'all CFA IDs/depths/endian conventions and both endian byte orders; '
          'single/multi-frame FITS and mean stacks match known channel values')

    source, project = check_processing(binary, folder, protected)
    check_no_clobber(binary, fixtures[0][0], source, project)
    for path, before in protected.items():
        assert digest(path) == before, f'input changed: {path}'
    print(f'inputs unchanged: {len(protected)} files')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path,
                        default=ROOT / 'dist/Darkroom.app/Contents/MacOS/Darkroom')
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-ser-check-', dir=os.environ.get('TMPDIR')) as name:
        folder = Path(name)
        verify(args.binary.resolve(), folder)


if __name__ == '__main__':
    main()
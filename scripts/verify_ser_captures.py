"""Compare two external PlanetarySystemStacker SER recordings with the native build."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits
from tifffile import imread


ROOT = Path(__file__).resolve().parents[1]
CAPTURES = {
    '16bit_mono.ser': '43820987b37e545ebb2c3fa724699e3dbb70835a474400f3cadcaa53544f8aa0',
    '8bit_mono.ser': '8214442ce5d93ccd5118429081dd027e44f1603d645b5f394c16b19e9e0dbbb5',
}


def maximum_opaque_rectangle(alpha):
    """Return (y, x, height, width) for the largest alpha == 1 rectangle."""
    covered = np.asarray(alpha) == 1.0
    height, width = covered.shape
    heights = np.zeros(width, dtype=np.int32)
    best_key = None
    best = None
    for bottom in range(height):
        heights += 1
        heights[~covered[bottom]] = 0
        stack = []
        for right in range(width + 1):
            current = int(heights[right]) if right < width else 0
            start = right
            while stack and stack[-1][1] > current:
                left, bar_height = stack.pop()
                rectangle_width = right - left
                area = bar_height * rectangle_width
                y = bottom - bar_height + 1
                key = (-area, y, left, -rectangle_width)
                if best_key is None or key < best_key:
                    best_key = key
                    best = (y, left, bar_height, rectangle_width)
                start = left
            if current and (not stack or stack[-1][1] < current):
                stack.append((start, current))
    return best


def verify(binary, src, expected_hash, folder):
    def run(operation, name, *args):
        target = folder / name
        result = subprocess.run([str(binary), operation, str(target), *map(str, args)],
                                check=True, timeout=100, capture_output=True, text=True)
        assert target.stat().st_size > 0
        print(result.stdout.split(str(target))[0].strip())
        if operation == 'ser-stack':
            assert ('4/8' if args[-1] == 0.5 else '7/7') in result.stdout
        return target

    raw = src.read_bytes()
    assert hashlib.sha256(raw).hexdigest() == expected_hash, src
    signature, _, cfa, flag, width, height, depth, n = struct.unpack_from('<14s7I', raw)
    assert (signature, cfa, flag, n) == (b'LUCAM-RECORDER', 0, 0, 20)
    samples = np.frombuffer(raw, dtype='<u2' if depth == 16 else 'u1',
                            count=n * width * height, offset=178).reshape(n, height, width)
    expected = samples.astype(np.float32) / ((1 << depth) - 1)
    for number in (4, 20):
        image = fits.getdata(run('ser', f'{number}.fits', src, number, number, 'siril'))
        assert image.dtype.kind == 'f' and image.dtype.itemsize == 4
        np.testing.assert_array_equal(image, expected[number - 1])
    avg = fits.getdata(run('ser-stack', 'avg.fits', src, 3, 9, 'siril', 'none', 'mean', 1))
    assert avg.shape == (height, width) and avg.dtype.kind == 'f' and avg.dtype.itemsize == 4
    error = float(np.abs(avg - expected[2:9].mean(axis=0, dtype=np.float64)).max())
    assert error < 3e-7, error
    print(src.name, 'frames 4 and 20 exact; seven-frame mean max absolute error:', error)
    project = run('ser', 'frames.darkroom', src, 4, 11, 'siril')
    aligned = run('align', 'align.darkroom', 'surface', project)
    assert np.isfinite(fits.getdata(run('convert', 'reopened.fits', aligned))).all()
    frame = run('ser-stack', 'lucky.fits', src, 4, 11, 'siril', 'surface', 'sigma', 0.5)
    stack = fits.getdata(frame)
    assert stack.dtype.kind == 'f' and stack.dtype.itemsize == 4 and np.isfinite(stack).all()
    # Partial coverage at registered borders requires a fourth FITS plane.
    assert stack.shape == (4, height, width)
    np.testing.assert_array_equal(stack[0], stack[1])
    np.testing.assert_array_equal(stack[0], stack[2])
    # All input pixels are opaque, and the chosen surface sequence moves by
    # only a few pixels. A tiny alpha deficit inside the frame can make a
    # strict opaque crop discard hundreds of rows even with correct RGB.
    np.testing.assert_array_equal(stack[3, 16:-16, 16:-16], 1.0)
    assert stack[0].std() > 0 and 0 <= stack[3].min() < 1 and stack[3].max() == 1
    stack_project = run('ser-stack', 'stack.darkroom', src, 4, 11, 'siril',
                        'surface', 'sigma', 0.5)
    reopened_stack = fits.getdata(run('convert', 'stack-reopened.fits', stack_project))
    assert reopened_stack.shape == stack.shape, (
        f'layered stack reopen changed shape: {reopened_stack.shape} != {stack.shape}')
    assert reopened_stack.dtype == stack.dtype
    np.testing.assert_array_equal(reopened_stack, stack)

    rectangle = maximum_opaque_rectangle(stack[3])
    assert rectangle is not None, f'{src.name} has no fully covered pixel'
    y, x, crop_height, crop_width = rectangle
    expected_crop = stack[:, y:y + crop_height, x:x + crop_width]
    assert np.all(expected_crop[3] == 1.0)
    trimmed_project = run('trim', 'trimmed.darkroom', stack_project)
    trimmed_standalone = fits.getdata(run('trim', 'trimmed.fits', stack_project))
    trimmed_reopened = fits.getdata(run('convert', 'trimmed-reopened.fits', trimmed_project))
    # Opaque mono FITS is two-dimensional; an alpha plane would mean incomplete trimming.
    assert trimmed_standalone.shape == (crop_height, crop_width), (
        f'trim shape {trimmed_standalone.shape} != {(crop_height, crop_width)}')
    assert trimmed_reopened.shape == trimmed_standalone.shape
    np.testing.assert_array_equal(trimmed_standalone, expected_crop[0])
    np.testing.assert_array_equal(trimmed_reopened, trimmed_standalone)

    sharp = imread(run('wavelets', 'sharp.tif', frame, '0.4,0.3,0.2,0,0,0', '0.001'))
    assert sharp.dtype == np.uint16 and sharp.shape == (height, width, 4) and sharp[..., 0].std() > 0
    assert hashlib.sha256(src.read_bytes()).hexdigest() == expected_hash
    print(src.name, 'source unchanged; registration, project reopen, sigma stack and TIFF16 OK;',
          f'full RGBA reopen exact; trim {crop_width}x{crop_height} at ({x}, {y}) exact')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('sources', type=Path, help='Folder containing the two original SER captures')
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/release/euv-darkroom')
    args = parser.parse_args()
    for name, digest in CAPTURES.items():
        with TemporaryDirectory(prefix='darkroom-ser-capture-') as folder:
            verify(args.binary.resolve(), args.sources.resolve() / name, digest, Path(folder))


if __name__ == '__main__':
    main()

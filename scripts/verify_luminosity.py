"""Check linear luminosity selections and masked layers independently of Rust."""
import argparse
import hashlib
from pathlib import Path
import struct
import subprocess
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits


def project(path):
    data = path.read_bytes()
    magic, version, width, height, active, count, selected = struct.unpack_from('<8s5IB', data)
    assert magic == b'DRKDOC01' and version in (2, 3) and active < count
    n = width * height
    pos = 29
    layers = []
    for _ in range(count):
        start = pos
        pos += 4 + struct.unpack_from('<I', data, pos)[0]
        visible, opacity, blend = struct.unpack_from('<BfB', data, pos)
        pos += 6
        assert visible in (0, 1) and 0 <= opacity <= 1
        if version >= 3:
            # The v3 clipping flag follows the blend mode, not the name.
            assert data[pos] in (0, 1)
            pos += 1
        has_mask, enabled, size = struct.unpack_from('<BBI', data, pos)
        pos += 6
        assert has_mask in (0, 1) and enabled in (0, 1)
        assert size == (n if has_mask else 0)
        mask = np.frombuffer(data, '<f4', size, pos) if has_mask else None
        pos += size * 4 + 80
        image = np.frombuffer(data, '<f4', n * 4, pos).reshape(n, 4)
        pos += n * 16
        layers.append((image, mask, enabled, visible, opacity, blend, memoryview(data)[start:pos]))
    selection = np.frombuffer(data, '<f4', n, pos) if selected else None
    assert len(data) == pos + selected * n * 4
    return layers, active, selection


def current_fixture(binary, source, destination):
    """Verify the entire v2 migration before testing byte-preserving edits on v3."""
    with source.open('rb') as stream:
        header = stream.read(29)
    magic, version = struct.unpack_from('<8sI', header)
    assert magic == b'DRKDOC01' and version in (2, 3)
    if version == 3:
        return source
    layers, _, selection = project(source)
    subprocess.run([str(binary), 'convert', str(destination), str(source)],
                   timeout=90, check=True, stdout=subprocess.PIPE)
    with destination.open('rb') as stream:
        assert stream.read(29) == header[:8] + struct.pack('<I', 3) + header[12:]
        for layer in layers:
            raw = layer[6]
            offset = struct.unpack_from('<I', raw)[0] + struct.calcsize('<IBfB')
            assert stream.read(offset) == raw[:offset]
            assert stream.read(1) == b'\0', 'v2 migration enabled clipping'
            assert stream.read(len(raw) - offset) == raw[offset:]
        if selection is not None:
            assert stream.read(selection.nbytes) == selection.tobytes()
        assert not stream.read(1), 'trailing data after v2 migration'
    return destination


def reference(image, lo, hi, edge):
    r, g, b, alpha = image.astype('f8').T
    y = g + (r - g) * .2126 + (b - g) * .0722
    pool = y[alpha > 0]
    assert pool.size
    # Reverse the deterministic reservoir update: the last accepted write wins.
    capacity = 131071
    if pool.size > capacity + 1:
        i = np.arange(capacity, pool.size - 1, dtype='uint64')
        x = i + np.uint64(0x9e3779b97f4a7c15)
        x = (x ^ (x >> 30)) * np.uint64(0xbf58476d1ce4e5b9)
        x = (x ^ (x >> 27)) * np.uint64(0x94d049bb133111eb)
        slots = (x ^ (x >> 31)) % (i + 1)
        valid = slots < capacity
        indices = np.arange(capacity, dtype='uint64')
        np.maximum.at(indices, slots[valid], i[valid])
        sample = np.r_[pool[indices], pool[-1]]
    else:
        sample = pool.copy()
    sample.sort()
    k = (sample.size - 1) // 1000
    black, white = sample[k], sample[-1-k]
    if black == white:
        black, white = pool.min(), pool.max()
    t = np.clip((y-black)/(white-black), 0, 1).astype('f4') if white > black else np.full(y.shape,.5,'f4')
    delta = np.maximum(np.float32(lo)-t, t-np.float32(hi))
    u = np.clip(1-delta/np.float32(edge), 0, 1) if edge else (delta <= 0).astype('f4')
    return np.where(alpha > 0, u*u*(3-2*u), 0).astype('f4')


def planes(path):
    data = fits.getdata(path).astype('f4')
    return data.reshape(data.shape[0], -1).T


def digest(path):
    result = hashlib.sha256()
    with path.open('rb') as data:
        for block in iter(lambda: data.read(1024*1024), b''):
            result.update(block)
    return result.digest()


def verify(binary, m13, photo, root):
    def run(op, name, *args):
        out = root / name
        subprocess.run([str(binary), op, str(out), *map(str,args)], timeout=90, check=True, stdout=subprocess.PIPE)
        return out

    inputs = (photo, m13)
    before = [digest(path) for path in inputs]
    raw = run('convert', 'base.fits', photo)
    lifted = run('develop', 'lifted.fits', raw, 'exposure=0.70')
    pair = run('layers', 'twilight.darkroom', raw, lifted)
    masked = run('luma', 'nocturne-shadows.darkroom', pair, 0, .07, .16, 'reveal')
    layers, active, selection = project(masked)
    assert len(layers) == 2 and active == 1 and selection is None
    for layer, source in zip(layers, (raw, lifted)):
        assert layer[3:6] == (1, 1., 0)
        np.testing.assert_array_equal(layer[0][:,:3], planes(source))
        assert np.all(layer[0][:,3] == 1)
    assert layers[0][1] is None and layers[1][2] == 1
    mask = reference(layers[1][0], 0, .07, .16)
    np.testing.assert_array_equal(layers[1][1], mask)
    assert np.any((mask > 0) & (mask < 1)) and mask.min() == 0 and mask.max() == 1
    expected = (1-mask[:,None])*planes(raw) + mask[:,None]*planes(lifted)
    result = planes(run('convert', 'nocturne-after.fits', masked))
    np.testing.assert_allclose(result, expected, rtol=2e-6, atol=1e-7)
    np.testing.assert_array_equal(result[mask==0], planes(raw)[mask==0])
    run('convert', 'nocturne-after.png', masked)
    run('convert', 'nocturne-before.png', raw)
    print('nocturne: full / soft / protected', *[np.count_nonzero(case) for case in (mask==1,(mask>0)&(mask<1),mask==0)])
    m13 = current_fixture(binary, m13, root / 'm13-migrated.darkroom')
    original, idx, initial = project(m13)
    assert len(original) == 6 and idx == 5 and initial is None
    image = original[idx][0]
    tones = reference(image, .78, 1, .10)
    stars = run('luma', 'm13-stars.darkroom', m13, .78, 1, .10, 'reveal')
    stack, idx2, sel = project(stars)
    assert len(stack)==6 and idx2==idx and sel is None and stack[idx][2]==1
    assert all(stack[i][6] == original[i][6] for i in range(idx))
    np.testing.assert_array_equal(stack[idx][0], image)
    np.testing.assert_array_equal(stack[idx][1], tones)
    composite = planes(run('convert', 'm13-masked.fits', stars))
    np.testing.assert_array_equal(composite[:,3], image[:,3]*tones)
    selected = run('luma', 'm13-bright.darkroom', m13, .78, 1, .10, 'select')
    np.testing.assert_array_equal(project(selected)[2], tones)
    edited = run('develop', 'm13-exposure.darkroom', selected, 'exposure=1')
    filtered = project(edited)[0][idx][0]
    np.testing.assert_array_equal(filtered[:,3], image[:,3])
    np.testing.assert_array_equal(filtered[tones==0], image[tones==0])
    np.testing.assert_allclose(filtered[:,:3], image[:,:3]*(1+tones[:,None]), rtol=2e-6, atol=1e-7)
    assert np.any((image[:,3] > 0) & (image[:,3] < 1))
    print('M13: full / soft / protected', *[np.count_nonzero(case) for case in (tones==1,(tones>0)&(tones<1),tones==0)])
    for p in (masked, stars, selected):
        copy = run('convert', 'roundtrip-'+p.name, p)
        assert copy.read_bytes() == p.read_bytes()
    assert before == [digest(path) for path in inputs]
    print('Linear layers, masks, alpha, source hashes and project round trips verified.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--m13', type=Path, default=Path('dist/examples/m13-stars/m13-stack.darkroom'))
    parser.add_argument('--photo', type=Path, default=Path('assets/nocturne.jpg'))
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-luma-') as folder:
        verify(args.binary.resolve(), args.m13, args.photo, Path(folder))

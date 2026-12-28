#!/usr/bin/env python3
"""Verify green-reference channel registration against independent FITS data."""
import argparse
import hashlib
import re
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np
from astropy.io import fits


def run(binary, source, out, *args, fail=False):
    fingerprint = hashlib.sha256(source.read_bytes()).digest()
    old = out.read_bytes() if out.exists() else None
    result = subprocess.run([binary, 'rgb-align', out, source, *map(str, args)],
                            capture_output=True, text=True, timeout=55)
    assert hashlib.sha256(source.read_bytes()).digest() == fingerprint
    if fail:
        assert result.returncode != 0 and (out.read_bytes() if out.exists() else None) == old, args
        return
    assert result.returncode == 0 and out.is_file(), (result.stderr, result.stdout)
    values = re.findall(r'(?:RX|RY|BX|BY) ([-+0-9.eE]+)', result.stdout)
    assert len(values) == 4, result.stdout
    return np.asarray(values, dtype=np.float32)


def oracle(image, offsets):
    y, x = np.indices(image.shape[1:], dtype=np.float64)
    output = image.copy()
    for c, dx, dy in [(0, *offsets[:2]), (2, *offsets[2:])]:
        sx, sy = x - float(dx), y - float(dy)
        h, w = image.shape[1:]
        valid = (sx >= 0) & (sy >= 0) & (sx <= w-1) & (sy <= h-1) & (image[3] > 0)
        a, b = np.floor(sx).astype(int), np.floor(sy).astype(int)
        num, den = np.zeros_like(x), np.zeros_like(y)
        for i in (a, a+1):
            for j in (b, b+1):
                coeff = (1 - abs(sx-i)) * (1 - abs(sy-j))
                u, v = np.clip(i, 0, w-1), np.clip(j, 0, h-1)
                weight = image[3, v, u] * coeff
                num += image[c, v, u] * weight
                den += weight
        valid &= den > 0
        output[c, valid] = num[valid] / den[valid]
    return output


def synthetic(h, w, red, blue):
    y, x = np.indices((h, w), dtype=np.float64)
    rng = np.random.default_rng(33296)
    points = [(rng.uniform(16,w-16), rng.uniform(16,h-16), rng.uniform(1.2,2.6),
               rng.uniform(1800,3000)) for _ in range(61)]
    out = np.ones((4,h,w), dtype=np.float32)
    for c, (dx, dy) in enumerate((red, (0,0), blue)):
        plane = np.full_like(x, 130.0+17*c)
        for cx, cy, width, strength in points:
            plane += strength*(1+c*.15)*np.exp(-((x-cx+dx)**2+(y-cy+dy)**2)/(2*width**2))
        out[c] = plane
    return out


def check(binary, root):
    src = root / 'signed.fits'
    image = np.random.default_rng(317).uniform(-200,800,(4,47,93)).astype('f4')
    image[3] = np.random.default_rng(322).choice([0, .125, .75, 1], image.shape[1:])
    image[3,8:13,13:18] = 0
    image[3,11:17,36:40] = 1
    image[0,8:13,13:18] = 1e28
    fits.writeto(src, image)
    for i, offsets in enumerate([(0,0,0,0), (1,-3,-2,1), (-.25,.625,1.5,-2.75),
                                 (-16,16,0,.01), (1.2,.875,-.345,3.01)]):
        dst = root / f'edit-{i}.darkroom'
        values = run(binary, src, dst, *offsets)
        assert values is not None
        np.testing.assert_array_equal(values, np.array(offsets,dtype='f4'))
        saved = dst.read_bytes()
        assert saved[:8] == b'DRKDOC01' and saved[28] == 0
        got = np.frombuffer(saved[-image.nbytes:], dtype='<f4').reshape(47,93,4).transpose(2,0,1)
        ref = oracle(image, values)
        np.testing.assert_allclose(got, ref, rtol=2e-6, atol=1e-6)
        np.testing.assert_array_equal(got[[1,3]],image[[1,3]])
        np.testing.assert_array_equal(got[:,image[3]==0],image[:,image[3]==0])
        if not i:
            np.testing.assert_array_equal(got, image)
        run(binary, src, dst, *offsets, fail=True)
    for bad in [('auto','0'), ('AUTO',), (17,0,0,0), ('NaN',0,0,0), (1,2,3), (0,0,'-inf',0)]:
        run(binary, src, root/'malformed.darkroom', *bad, fail=True)
    print('manual: 5 planes verified against bilinear oracle; exact green, alpha and hidden pixels; no clobber')
    for i, ref in enumerate([(-3,2,2,-1), (1.4,-2.35,-3.2,1.7), (0,0,0,0)]):
        raw = synthetic(249,383,ref[:2],ref[2:])
        path = root / f'stars-{i}.fits'
        fits.writeto(path, raw[:3])
        dest = root / f'corrected-{i}.fits'
        values = run(binary, path, dest, 'auto')
        assert values is not None
        error = abs(values-np.array(ref)).max()
        assert error < .2, (values,ref,error)
        if i == 2:
            np.testing.assert_array_equal(values, np.zeros(4))
        actual = fits.getdata(dest)
        np.testing.assert_allclose(actual[:3],oracle(raw,values)[:3],rtol=2e-6,atol=1e-5)
        if i < 2:
            def mismatch(rgb):
                return np.mean([np.mean(abs((rgb[j]-130-17*j)/(1+j*.15)-(rgb[1]-147)/1.15)) for j in (0,2)])
            ratio = mismatch(actual)/mismatch(raw)
            assert ratio < .15, ratio
            print('stars', i, values.tolist(), 'max error px', float(error), 'residual ratio',float(ratio))
    y,x = np.indices((117,213))
    for k,plane in enumerate([np.ones((117,213)), x%4, y, np.cos(x*.2)]):
        flat = root / f'unsupported-{k}.fits'
        fits.writeto(flat, np.stack([plane]*3).astype('f4'))
        run(binary, flat, root/'unlikely.fits','auto', fail=True)
    print('flat / 1D unsupported scenes rejected')
    for i, shift in enumerate([7.25, 7.5, 7.75]):
        raw = synthetic(249, 383, (shift, 0), (0, 0))
        path = root / f'boundary-{i}.fits'
        fits.writeto(path, raw[:3])
        values = run(binary, path, root/f'boundary-{i}.darkroom', 'auto')
        assert values is not None and abs(values[0] - shift) < .2, (shift, values)
    for i, shift in enumerate([8.0, 8.25]):
        raw = synthetic(249, 383, (shift, 0), (0, 0))
        path = root / f'outside-{i}.fits'
        fits.writeto(path, raw[:3])
        run(binary, path, root/f'outside-{i}.darkroom', 'auto', fail=True)
    print('search boundary: 7.25/7.5/7.75 accepted; 8/8.25 rejected')
    raw = synthetic(249, 383, (2.35, -1.4), (-3.2, 4.45))
    yy, xx = np.indices(raw.shape[1:], dtype=np.float64)
    opaque = (xx >= 60) & (xx < 190) & (yy >= 80) & (yy < 170)
    texture = .5 + .2*np.sin(xx*.08) + .15*np.cos(yy*.07) + .1*np.sin((xx+yy)*.04)
    for channel, gain in enumerate((1.4, .85, 2.1)):
        raw[channel, ~opaque] = texture[~opaque] * gain
    raw[3, ~opaque] = 1e-6
    path = root/'low-alpha.fits'
    fits.writeto(path, raw)
    values = run(binary, path, root/'low-alpha.darkroom', 'auto')
    assert values is not None
    np.testing.assert_allclose(values, [2.35, -1.4, -3.2, 4.45], atol=.2)
    print('low-alpha surround ignored; opaque subject offsets preserved')


def check_injected(binary, root, examples):
    # Test with recognizable real structure, not naturally occurring shifts:
    # copy one plane and inject known red and blue translations into the copies.
    for name, src in [('m13', examples/'dist/examples/m13-stars/m13-trimmed.fits'),
                      ('landscape', examples/'assets/nocturne.jpg')]:
        fingerprint = hashlib.sha256(src.read_bytes()).digest()
        if name == 'landscape':
            linear = root / 'landscape.fits'
            subprocess.run([binary,'convert',linear,src], check=True, timeout=60)
            reference = fits.getdata(linear)[1]
        else:
            reference = fits.getdata(src)
        path, out = root / (name+'-in.fits'), root / (name+'-out.fits')
        zero = np.stack([np.roll(reference,(2,-4),(0,1)), reference,
                         np.roll(reference,(-1,3),(0,1))]).astype('f4')
        fits.writeto(path, zero)
        result = run(binary, path, out, 'auto')
        np.testing.assert_array_equal(result, [4,-2,-3,1])
        for channel in fits.getdata(out)[:3]:
            np.testing.assert_array_equal(channel[9:-9,9:-9], reference[9:-9,9:-9])
        assert hashlib.sha256(src.read_bytes()).digest() == fingerprint
        print(name, 'injected displacement recovered, interior identical')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--examples', type=Path, help='Workspace root with the bundled M13 and landscape examples')
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-rgb-') as tmp:
        check(args.binary.resolve(), Path(tmp))
        if args.examples:
            check_injected(args.binary.resolve(), Path(tmp), args.examples.resolve())

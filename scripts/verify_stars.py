"""Exercise stellar selections against a known field and a real FITS exposure."""
from pathlib import Path
import numpy as np
from astropy.io import fits
import argparse
import subprocess
from tempfile import TemporaryDirectory

from verify_luminosity import digest, project


def field():
    y, x = np.mgrid[:384, :512]
    rng = np.random.default_rng(81003)
    gray = 1200 + .23*x - .18*y + rng.normal(0., 3., x.shape)
    stars = []
    for i in range(9):
        for j in range(12):
            px = 19 + 42*j + rng.uniform(-2, 2)
            py = 17 + 35*i + rng.uniform(-2, 2)
            stars.append((px, py))
            width = (1.05, 1.25, 1.55)[(i+j)%3]
            profile = np.exp(-((x-px)**2+(y-py)**2)/(2*width**2))
            gray += rng.uniform(170., 700.) * profile
    gray[348,48] += 30000
    gray[350,123:125] += 30000
    gray[344:346, 184:270] += 920
    gray += 2500*np.exp(-((x-397)**2+(y-347)**2)/(2*18**2))
    return gray.astype('f4'), stars




def run(binary, folder, operation, name, source, *parameters):
    target = folder / name
    result = subprocess.run([str(binary), operation, str(target), str(source), *map(str, parameters)],
                            capture_output=True, text=True, timeout=90)
    if result.returncode:
        raise AssertionError(result.stderr or result.stdout)
    print(result.stdout.strip())
    return target


def evaluate(binary, folder, src, label):
    original = digest(src)
    values = fits.getdata(src).astype('f4')
    pair = []
    for op in ['select', 'protect', 'reveal']:
        dst = run(binary, folder, 'stars', label+'-'+op+'.darkroom', src, 5, 3, 2, op)
        layers, active, selection = project(dst)
        assert len(layers) == 1 and active == 0
        image, mask, enabled, visible = layers[0][:4]
        assert visible and np.all(image[:,3] == 1)
        for channel in range(3):
            np.testing.assert_array_equal(image[:,channel], values.ravel())
        if op == 'reveal':
            assert enabled and selection is None
            np.testing.assert_array_equal(mask, pair[0].ravel())
        else:
            assert mask is None and selection is not None
            assert np.all((selection >= 0) & (selection <= 1))
            pair.append(selection.reshape(values.shape).copy())
    stars, background = pair
    np.testing.assert_array_equal(background, 1-stars)
    assert np.any((stars>0)&(stars<1)) and stars.max()==1 and stars.min()==0
    sky = folder / (label+'-protect.darkroom')
    edited = run(binary, folder, 'develop', label+'-sky.darkroom', sky, 'exposure=1')
    raw, _, selection = project(edited)
    np.testing.assert_array_equal(selection, background.ravel())
    pixels = raw[0][0]
    for c in range(3):
        output = pixels[:,c].reshape(values.shape)
        np.testing.assert_array_equal(output[stars==1], values[stars==1])
        np.testing.assert_array_equal(output[stars==0], 2*values[stars==0])
        np.testing.assert_allclose(output, values*(1+background), rtol=2e-6, atol=1e-6)
    copy = run(binary, folder, 'convert', label+'-roundtrip.darkroom', sky)
    assert copy.read_bytes() == sky.read_bytes() and original == digest(src)
    return stars


def verify(binary, horse, folder):
    image, points = field()
    src = folder / 'stars.fits'
    fits.writeto(src, image)
    weights = evaluate(binary, folder, src, 'known')
    hits = sum(weights[round(y),round(x)] == 1 for x,y in points)
    print('known centers fully selected:', hits, '/', len(points))
    assert hits == len(points)
    near = np.zeros_like(weights, dtype=bool)
    for x,y in points:
        i,j=round(x),round(y)
        near[j-6:j+7,i-6:i+7] = True
    assert not weights[~near].any(), 'detected outside source footprints'
    assert not weights[330:].any(), 'impulse, ridge or diffuse object selected'
    if horse is None:
        return
    assert digest(horse).hex() == 'c4bcc0bccbadf1488e4e361c0d8f04255dc344ff401fd4827139b3354eafe863'
    stars = evaluate(binary, folder, horse, 'horsehead')
    assert stars.shape == (893,891)
    # Preselected from the raw exposure by high 9-pixel annular contrast,
    # compact cores and quiet wings. These are image landmarks, not a catalog.
    peaks = [(68,216),(325,591),(107,519),(224,172),(338,255),(850,71),
             (381,353),(478,795),(44,80),(874,93),(355,216),(91,183),
             (554,568),(632,151)]
    hits = sum(stars[y,x]==1 for x,y in peaks)
    quiet = [(690,245),(683,438),(800,560),(590,595),(411,75)]
    print('HorseHead bright landmark cores:',hits,'/',len(peaks),
          'full/soft:',int(np.sum(stars==1)),int(np.sum((stars>0)&(stars<1))))
    assert hits >= 10 and not any(stars[y,x] for x,y in quiet)
    assert 0 < stars.mean() < .15


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    parser.add_argument('--horsehead',type=Path,help='Path to the unmodified Astropy HorseHead.fits sample')
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-stars-') as temporary:
        verify(args.binary.resolve(), args.horsehead, Path(temporary))

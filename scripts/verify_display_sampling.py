"""Check periodic FITS images against exact levels and a rendered Web reference."""
import argparse
import base64
from functools import partial
import hashlib
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory
import threading

import numpy as np
from astropy.io import fits


CASES = (
    (255, 257, 17), (256, 256, 2), (65537, 1, 3), (131071, 1, 7),
    (256, 512, 2), (513, 512, 4), (1024, 512, 8), (2048, 512, 16),
    (64, 65536, 64), (8192, 512, 64), (1, 131072, 2),
)


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


def levels(binary, src, out):
    subprocess.run([binary, 'levels', out, src], check=True, stdout=subprocess.DEVNULL, timeout=45)


def verify_levels(binary, folder):
    for index, (width, height, period) in enumerate(CASES):
        src = folder / f'period-{index}.fits'
        out = folder / f'out-{index}.fits'
        repeat = folder / f'repeat-{index}.fits'
        phase = (np.arange(width * height, dtype=np.uint32) % period).reshape(height, width)
        fits.writeto(src, phase.astype('f4') + 1000)
        before = digest(src)
        levels(binary, src, out)
        levels(binary, src, repeat)
        assert digest(src) == before and digest(out) == digest(repeat), src
        # Every phase occupies more than 0.1% of the full image, so neither
        # endpoint can be removed by robust trimming. No sampling code here.
        reference = phase.astype('f4') / np.float32(period - 1)
        np.testing.assert_array_equal(fits.getdata(out), reference, err_msg=str(src))
    print(f'Exact float32 levels, repeat bytes and original files: {len(CASES)} cases OK')


def render(page, url, source):
    # Install interception before the first click, not in a later frame.
    page.on('filechooser', lambda chooser: None)
    page.goto(url)
    page.bring_to_front()
    page.wait_for_selector('canvas[data-ready]', timeout=25000)
    page.wait_for_function("""() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const row = ctx.getImageData(210, 300, 470, 1).data;
        let colorful = 0;
        for (let i = 0; i < row.length; i += 4) {
            if (Math.abs(row[i] - row[i+2]) > 10) colorful++;
        }
        return colorful > 120;
    }""", timeout=15000)
    with page.expect_file_chooser(timeout=10000) as event:
        page.mouse.click(562, 24)
    event.value.set_files(source)
    page.wait_for_function("""() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const row = ctx.getImageData(108, 401, 704, 1).data;
        for (let i = 0; i < row.length; i += 4) {
            if (row[i] !== row[i+1] || row[i] !== row[i+2] || row[i+3] !== 255) return false;
        }
        return true;
    }""", timeout=18000)
    assert page.evaluate("window.dispatchEvent(new Event('beforeunload', {cancelable:true}))"), source
    raw = page.evaluate("""() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const bytes = ctx.getImageData(108, 260, 704, 280).data;
        let str = '';
        for (let i = 0; i < bytes.length; i += 8192) {
            str += String.fromCharCode(...bytes.subarray(i, i + 8192));
        }
        return btoa(str);
    }""")
    return np.frombuffer(base64.b64decode(raw), dtype=np.uint8).reshape(280, 704, 4)


def verify_web(binary, web, folder):
    from playwright.sync_api import sync_playwright

    assert (web / 'index.html').is_file(), web
    handler = partial(SimpleHTTPRequestHandler, directory=str(web))
    server = ThreadingHTTPServer(('127.0.0.1', 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    url = f'http://127.0.0.1:{server.server_port}/'
    try:
        with sync_playwright() as pw:
            browser = pw.chromium.launch(channel='chrome', headless=True)
            errors = []
            for counts in (True, False):
                # Exactly one column in 32 contradicts the rest of the frame.
                x = np.arange(2048, dtype=np.float32)
                y = np.arange(1024, dtype=np.float32)[:, None]
                values = np.where(x % 32 == 0, 0.0 if counts else 1500 + y,
                                  1000 + y if counts else 0.20 + y / 2048).astype('f4')
                source = folder / f'stripes-{counts}.fits'
                reference = folder / f'reference-{counts}.fits'
                fits.writeto(source, values)
                before = digest(source)
                if counts:
                    levels(binary, source, reference)
                    assert abs(np.max(fits.getdata(reference)) - 1.0) < 0.005
                else:
                    # Ordinary display clips high values but never stretches the field.
                    fits.writeto(reference, np.minimum(values, 1.0))
                images = []
                for path in (source, reference):
                    page = browser.new_page(viewport={'width': 1280, 'height': 800})
                    page.on('pageerror', lambda exc: errors.append(str(exc)))
                    try:
                        images.append(render(page, url, path))
                    finally:
                        page.close()
                assert not errors, errors
                assert digest(source) == before, source
                assert np.ptp(images[1][:, :, 0]) > 10, 'flat reference image'
                np.testing.assert_array_equal(images[0], images[1], err_msg=str(source))
                print('Dominant HDR' if counts else 'Sparse HDR', ': 197120 exact canvas pixels')
            browser.close()
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', type=Path, required=True)
    parser.add_argument('--web-dir', type=Path, help='Also exercise the unpacked Web build in Chromium')
    args = parser.parse_args()
    with TemporaryDirectory(prefix='darkroom-sampling-') as temp:
        binary, folder = args.binary.resolve(), Path(temp)
        verify_levels(binary, folder)
        if args.web_dir:
            verify_web(binary, args.web_dir.resolve(), folder)


if __name__ == '__main__':
    main()

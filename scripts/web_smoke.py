"""Exercise the actual WebAssembly build in an installed Chromium browser."""
import argparse
import csv
import io
import json
import math
import re
import struct
import subprocess
import sys
import threading
import zlib
from tempfile import TemporaryDirectory
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path

try:
    from playwright.sync_api import TimeoutError, sync_playwright
except ImportError:
    TimeoutError = Exception
    sync_playwright = None


def solid_png(width, height, rgb):
    def chunk(name, data):
        return struct.pack('>I', len(data)) + name + data + struct.pack('>I', zlib.crc32(name + data))

    header = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)
    pixels = (b'\0' + bytes(rgb) * width) * height
    return (b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header)
            + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b''))


def selected_layer_header(width, height):
    data = struct.pack('<8s5IB', b'DRKDOC01', 3, width, height, 0, 1, 1)
    data += struct.pack('<I1sBfBBBBI', 1, b'L', 1, 1.0, 0, 0, 0, 0, 0)
    return data + struct.pack('<20f', *([0, .25, .5, .75, 1] * 4))


def wait_meter_scope(page, selected):
    # Wait for both scope controls, not a toast or an in-flight save guard.
    page.wait_for_function("""selected => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const active = x => ctx.getImageData(x, 193, 1, 1).data[0] > 200;
        return active(960) === !selected && active(1058) === selected;
    }""", arg=selected, timeout=8000)


def range_fixture():
    width, height = 128, 64
    pixels, coverage = bytearray(), bytearray()
    samples = [((1.5, .25, .25, 1), 0), ((1, 0, .25, 1), 1),
               ((.25, .25, .25, 1), 0), ((.25, -.5, .25, 1), .75),
               ((.25, .25, .25, 1), 0), ((2, -.25, .25, 0), 1),
               ((.25, .25, 1.5, 1), .25), ((.25, .25, .25, 1), 1)]
    for y in range(height):
        for x in range(width):
            rgba, weight = samples[y//32 * 4 + x//32]
            pixels += struct.pack('<4f', *rgba)
            coverage += struct.pack('<f', weight)
    return selected_layer_header(width, height) + pixels + coverage


def verify_linear_range(page, binary):
    def idle(reason):
        try:
            page.wait_for_function(
                "() => window.dispatchEvent(new Event('beforeunload', {cancelable:true}))",
                timeout=12000)
        except TimeoutError as error:
            raise AssertionError(f'{reason}: editor did not become idle') from error
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def view_click(x, y):
        click(x, y)
        idle(f'view click ({x}, {y})')

    def save():
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        project = saved.value.path().read_bytes()
        idle('project save')
        return project

    def export_png():
        with page.expect_download(timeout=12000) as exported:
            click(1245, 22)
        photo = exported.value.path().read_bytes()
        idle('PNG export')
        assert photo[16:25] == struct.pack('>IIB', 128, 64, 16)
        return photo

    def wait_swatches(upper, lower):
        page.wait_for_function("""([a,b]) => {
            const ctx = document.querySelector('canvas').getContext('2d');
            return ctx.getImageData(802, 235, 1, 1).data[0] === a &&
                   ctx.getImageData(560, 479, 1, 1).data[2] === b;
        }""", arg=[upper, lower], timeout=8000)

    data = range_fixture()
    with page.expect_file_chooser(timeout=10000) as opened:
        click(562, 24)
    opened.value.set_files({'name': 'limits.darkroom', 'mimeType': 'application/octet-stream', 'buffer': data})
    idle('fixture import')
    wait_swatches(120, 163)
    assert save() == data
    click(1235, 64)   # File
    click(1180, 113)  # Data panel
    def meter_scope(selected):
        wait_meter_scope(page, selected)
        return page.screenshot(clip={'x': 945, 'y': 224, 'width': 302, 'height': 270})

    png = export_png()
    panel = {'x': 945, 'y': 224, 'width': 302, 'height': 270}
    closed_panel = page.screenshot(clip=panel)
    view_click(1008, 193)  # Analyze the unmodified weight planes.
    def coverage_scope(index):
        page.wait_for_function("""index => {
            const ctx = document.querySelector('canvas').getContext('2d');
            return [960, 1058, 1174].every((x, i) =>
                (ctx.getImageData(x, 193, 1, 1).data[0] > 200) === (i === index));
        }""", arg=index, timeout=8000)
        return page.screenshot(clip={'x': 945, 'y': 263, 'width': 302, 'height': 230})

    geometry = coverage_scope(0)
    def wait_gray(values):
        page.wait_for_function("""expected => {
            const ctx = document.querySelector('canvas').getContext('2d');
            return expected.every((value,i) => {
                const x = [131, 345, 560, 802][i%4], y = i<4 ? 235 : 479;
                const [r,g,b,a] = ctx.getImageData(x,y,1,1).data;
                return r===value && g===value && b===value && a===255;
            });
        }""", arg=values, timeout=8000)

    view_click(1095, 234)  # Inspect the raw selection, including the transparent swatch.
    wait_gray([0,255,0,191,0,255,64,255])
    assert save() == data and export_png() == png, 'grayscale preview leaked into output'
    wait_gray([0,255,0,191,0,255,64,255])
    view_click(1104, 193)
    wait_gray([255,255,255,255,255,0,255,255])
    assert coverage_scope(1) != geometry, 'alpha shows stale selection geometry'

    # Send a burst in one event turn, before the first proof can return.
    # A required submission must block beforeunload in that same turn; waiting
    # for idle alone would accept a missing listener or a dropped event.
    def burst(*points, require_busy=False):
        busy = page.evaluate("""points => {
            const canvas = document.querySelector('canvas');
            for (const [x, y] of points) {
                for (const type of ['pointermove', 'pointerdown', 'pointerup']) {
                    canvas.dispatchEvent(new PointerEvent(type, {
                        clientX:x, clientY:y, pointerType:'mouse', pointerId:1, isPrimary:true,
                        bubbles:true, cancelable:true, button:type==='pointermove' ? -1 : 0,
                        buttons:type==='pointerdown' ? 1 : 0
                    }));
                }
            }
            return !window.dispatchEvent(new Event('beforeunload', {cancelable:true}));
        }""", points)
        if require_busy:
            assert busy, 'same-turn proof burst did not reserve the editor'
        idle(f'proof burst {points}')

    select, alpha, toggle = (986, 193), (1104, 193), (1095, 234)
    missing, close = (1209, 193), (1180, 234)
    selection_gray = [0,255,0,191,0,255,64,255]
    alpha_gray = [255,255,255,255,255,0,255,255]
    burst(select, require_busy=True)
    wait_gray(selection_gray)
    gray_selection = coverage_scope(0)
    burst(alpha, select, require_busy=True)
    wait_gray(selection_gray)
    assert coverage_scope(0) == gray_selection, 'a late alpha proof replaced the selection'
    burst(alpha, alpha, require_busy=True)
    wait_gray(alpha_gray)
    coverage_scope(1)
    burst(select, toggle, require_busy=True)
    wait_swatches(120, 163)
    assert save() == data and export_png() == png, 'a canceled proof changed the document'
    wait_swatches(120, 163)
    view_click(*select)
    assert coverage_scope(0) == geometry, 'returning to the photo changed the measurements'
    # Start on the photo's selection tab, then cancel and re-request another
    # channel without yielding to the first worker.
    burst(select, toggle, toggle, toggle, alpha, require_busy=True)
    wait_gray(alpha_gray)
    assert coverage_scope(1) != geometry, 're-requested alpha shows stale selection geometry'
    assert save() == data and export_png() == png, 'a re-requested proof changed the document'
    wait_gray(alpha_gray)
    # Close the analysis while a different channel proof is still in flight.
    burst(select, close, require_busy=True)
    wait_swatches(120, 163)
    assert page.screenshot(clip=panel) == closed_panel, 'closing coverage in flight left the analysis open'
    assert save() == data and export_png() == png, 'closing coverage in flight changed the document'
    wait_swatches(120, 163)
    view_click(1008, 193)
    assert coverage_scope(0) == geometry, 'reopened coverage changed the measurements'
    burst(toggle, require_busy=True)
    wait_gray(selection_gray)
    burst(missing)
    assert coverage_scope(2) != geometry, 'missing mask shows selection weights'
    wait_swatches(120, 163)  # Missing channels restore the photo, not a stale gray buffer.
    with page.expect_download(timeout=9000) as report:
        view_click(1008, 234)
    assert report.value.suggested_filename == 'Darkroom-Coverage.csv'
    raw = report.value.path().read_bytes()
    rows = list(csv.reader(io.StringIO(raw.decode('ascii'))))
    assert len(rows) == 4 and all(len(row) == 17 for row in rows)
    assert rows[1] == 'selection,present,1,128,64,3072,2048,3072,5120,4096,50,32,0,96,64,77.5,33.5'.split(',')
    assert rows[2][:11] == 'alpha,visible,1,128,64,1024,0,7168,7168,7168,87.5'.split(',')
    assert rows[3] == ['mask', 'absent', '1', '128', '64'] + ['']*12
    if binary:
        with TemporaryDirectory(prefix='darkroom-coverage-') as tmp:
            src, dst = Path(tmp) / 'swatches.darkroom', Path(tmp) / 'planes.csv'
            src.write_bytes(data)
            subprocess.run([str(binary.resolve()), 'coverage', str(dst), str(src)], check=True, timeout=30)
            assert dst.read_bytes() == raw, 'native and browser report bytes differ'
    assert save() == data and export_png() == png, 'analysis or report modified the document'
    view_click(*close)  # Close coverage.
    print('Chromium: coverage CSV includes hidden weights, alpha and absent mask; unchanged project OK')
    print('Chromium: grayscale selection and alpha, missing mask fallback and unchanged PNG OK')
    view_click(1114, 193)  # Meter both scopes; selection opens first.
    selected_stats = meter_scope(True)
    wait_swatches(120, 163)
    view_click(993, 193)
    assert meter_scope(False) != selected_stats, 'scope button changed but statistics did not'
    view_click(1104, 193)
    assert meter_scope(True) == selected_stats, 'selection reading drifted'
    assert save() == data, 'meter changed the document or coverage'
    assert export_png() == png, 'meter affected the exported image'
    view_click(1209, 193)  # Close the reading.
    view_click(1044, 154)  # Levels
    warning = (1100, 420)
    photo = {'x': 90, 'y': 225, 'width': 730, 'height': 265}
    original = page.screenshot(clip=photo)
    burst(warning, require_busy=True)  # Prove the same-turn driver reaches the button.
    page.wait_for_function("""() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const pixel = (x, y) => ctx.getImageData(x, y, 1, 1).data;
        const low = pixel(802, 235), high = pixel(560, 479);
        return low[2] > 185 && low[0] < 85 && high[0] > 180 && high[2] < 100 &&
               pixel(95, 235)[0] === 132 && pixel(328, 235)[2] === 137 && pixel(328, 479)[0] === 11;
    }""", timeout=8000)
    assert save() == data, 'display warning modified project pixels or coverage'
    assert export_png() == png, 'warning appeared in the exported PNG'
    marked = page.screenshot(clip=photo)
    assert marked != original
    view_click(*warning)  # Hide warnings
    wait_swatches(120, 163)
    burst(warning, warning, require_busy=True)
    assert save() == data and export_png() == png
    assert page.screenshot(clip=photo) == original, 'canceled warning returned after a double click'
    burst(warning, warning, warning, require_busy=True)
    assert page.screenshot(clip=photo) == marked, 'third click did not restore the warning'
    burst(warning, warning, require_busy=True)  # Start with a visible overlay too.
    assert page.screenshot(clip=photo) == marked, 'second click on visible warning was lost'
    view_click(*warning)
    wait_swatches(120, 163)
    for x, selected, weight, red, blue in [(1172, 6, .25, 71, 163), (1010, 3, .75, 120, 132)]:
        click(x, 381)
        wait_swatches(red, blue)
        mask = b''.join(struct.pack('<f', weight if y//32*4 + col//32 == selected else 0)
                        for y in range(64) for col in range(128))
        assert save() == data[:-len(mask)] + mask, 'wrong coverage or modified layer'
        click(1157, 24)  # Undo
        wait_swatches(120, 163)
        assert save() == data, 'one undo must restore every weight and every source pixel'
        assert page.screenshot(clip=photo) == original, 'undo restored stale warning pixels'
    print('Chromium: range toggle bursts, selection undo, project and PNG16 bytes OK')


def verify_hot_pixel(page, binary):
    # Wider than the grade proxy: finding outliers after reduction would smear each speck.
    w, h = 1536, 256
    header = struct.pack('<8s5IB', b'DRKDOC01', 3, w, h, 0, 1, 0)
    header += struct.pack('<I1sBfBBBBI', 1, b'L', 1, 1.0, 0, 0, 0, 0, 0)
    header += struct.pack('<20f', *([0, .25, .5, .75, 1] * 4))
    base = struct.pack('<4f', .0625, .0625, .0625, 1)
    spike = struct.pack('<4f', 1, .0625, .0625, 1)
    row = base * w
    noisy = (base + spike + base * 2) * (w // 4)
    # A red/green pair outside the sampled canvas region must survive the full export.
    green = struct.pack('<4f', .0625, .875, .0625, 1)
    paired = base * 7 + spike + green + base * (w - 9)
    expected = header + row * (h - 1) + paired
    source = header + (row + noisy + row * 2) * (h // 4 - 1) + row + noisy + row + paired

    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=15000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def expect(clean):
        page.wait_for_function("""clean => {
            const p = document.querySelector('canvas').getContext('2d').getImageData(360, 372, 200, 24).data;
            let spikes = 0;
            for (let i = 0; i < p.length; i += 4) {
                if (p[i+1] !== 71 || p[i+2] !== 71 || p[i+3] !== 255) return false;
                if (p[i] !== 71) spikes++;
            }
            return clean ? spikes === 0 : spikes > 100;
        }""", arg=clean, timeout=6500)

    with page.expect_file_chooser(timeout=5000) as choice:
        click(562, 24)
    choice.value.set_files({'name': 'speck.darkroom', 'mimeType': 'application/octet-stream',
                            'buffer': source})
    expect(False)
    assert save() == source
    click(1101, 152)  # Source-pixel preview
    expect(True)
    # A trial is not a document. Save must be blocked until reset or apply.
    downloads = []

    def record(item):
        downloads.append(item)

    page.on('download', record)
    try:
        click(680, 22)
        click(1100, 113)
        expect(False)
        assert not downloads, 'preview allowed a project download'
    finally:
        page.remove_listener('download', record)
    assert save() == source, 'reset changed document history'
    click(1101, 152)
    expect(True)
    click(1212, 113)
    expect(True)
    edited = save()
    assert edited == expected, 'expected red specks removed and adjacent red/green pair preserved'
    expect(True)
    click(1157, 23)
    expect(False)
    assert save() == source, 'one undo must restore the entire project'
    if binary:
        with TemporaryDirectory(prefix='hot-pixel-') as folder:
            src, dst = (Path(folder) / name for name in ('in.darkroom', 'out.darkroom'))
            src.write_bytes(source)
            subprocess.run([str(binary), 'develop', str(dst), str(src), 'hot_pixel=1'], check=True)
            assert dst.read_bytes() == edited and src.read_bytes() == source
    print('Chromium: hot pixel preview, reset, apply and byte-exact undo OK')


def verify_gray_card(page):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=10000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def expect_pixel(rgb):
        page.wait_for_function("""rgb => {
            const ctx = document.querySelector('canvas').getContext('2d');
            const p = ctx.getImageData(420, 350, 1, 1).data;
            return rgb.every((value, i) => value === p[i]) && p[3] === 255;
        }""", arg=rgb, timeout=6000)

    def trial():
        click(1235, 64)   # File
        click(1180, 113)  # Data
        click(1100, 154)  # Sample
        click(500, 400)   # Sample away from the verification point
        click(1100, 260)  # Gray card
        expect_pixel([124, 124, 124])

    original = [115, 121, 139]
    with page.expect_file_chooser(timeout=5000) as choice:
        click(562, 24)
    choice.value.set_files({'name': 'reference.png', 'mimeType': 'image/png',
                            'buffer': solid_png(128, 96, original)})
    expect_pixel(original)
    baseline = save()
    trial()
    click(1100, 113)  # Reset draft
    expect_pixel(original)
    assert save() == baseline, 'white balance trial modified the original'
    trial()
    click(1212, 113)  # Apply
    edited = save()
    assert len(edited) == len(baseline) and edited != baseline, 'missing white balance edit'
    expect_pixel([124, 124, 124])
    click(1157, 23)
    expect_pixel(original)
    assert save() == baseline, 'undo did not restore the original white balance'
    print('Chromium: gray card, neutral preview, reset, commit and byte-exact undo OK')


def verify_png_precision(page, binary):
    # Near-half samples from a linear night scene; 8-bit canvas agreement is insufficient.
    count = 64 * 32
    rgb = struct.pack('<3If', 0x3D78D8E4, 0x3F0D3FBC, 0x3D6AAFF3, 1.0)
    data = selected_layer_header(64, 32) + rgb * count + struct.pack('<f', 1.0) * count
    with page.expect_file_chooser(timeout=10000) as chooser:
        page.mouse.click(562, 24)
    chooser.value.set_files({'name': 'threshold.darkroom', 'mimeType': 'application/octet-stream', 'buffer': data})
    page.wait_for_function("""() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const c = ctx.getImageData(350, 300, 1, 1).data;
        return c[0] === 70 && c[1] === 196 && c[2] === 68;
    }""", timeout=12000)
    with page.expect_download(timeout=12000) as result:
        page.mouse.click(1245, 22)
    png = result.value.path().read_bytes()
    assert png[16:26] == struct.pack('>IIBB', 64, 32, 16, 6)
    compressed = bytearray()
    pos = 8
    while pos < len(png):
        size, kind = struct.unpack_from('>I4s', png, pos)
        if kind == b'IDAT':
            compressed.extend(png[pos+8:pos+8+size])
        pos += 12 + size
    # Every PNG predictor is zero at the top-left sample.
    first = struct.unpack_from('>4H', zlib.decompress(compressed), 1)
    assert first == (17918, 50362, 17399, 65535), first
    if binary is not None:
        with TemporaryDirectory(prefix='darkroom-precision-') as folder:
            src, dest = Path(folder) / 'input.darkroom', Path(folder) / 'native.png'
            src.write_bytes(data)
            subprocess.run([str(binary.resolve()), 'convert', str(dest), str(src)], check=True, timeout=45)
            assert dest.read_bytes() == png, 'native and Web 16-bit color rounding differs'
    print('Chromium: PNG16 half-step precision OK')


def verify_meter_exposure(page):
    # A solid subject, a half-selected edge, then two protected bands. Weighted Y
    # is .09 in the selection but .36 globally: the two trials must be opposites.
    values = (.045, .18, .5, .715)
    pixels = b''.join(struct.pack('<4f', y, y, y, 1) * 32 for y in values) * 64
    header = selected_layer_header(128, 64)
    mask = b''.join(struct.pack('<f', w) * 32 for w in (1, .5, 0, 0)) * 64
    data = header + pixels + mask

    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def subject(y):
        expected = round(255 * (1.055 * y ** (1/2.4) - .055))
        page.wait_for_function("""v => {
            const ctx = document.querySelector('canvas').getContext('2d');
            const p = ctx.getImageData(130, 325, 1, 1).data;
            return p[0] === v && p[1] === v && p[2] === v && p[3] === 255;
        }""", arg=expected, timeout=9000)

    with page.expect_file_chooser(timeout=10000) as chooser:
        click(562, 24)
    chooser.value.set_files({'name': 'exposure.darkroom', 'mimeType': 'application/octet-stream', 'buffer': data})
    subject(.045)
    assert save() == data
    click(1235, 64)
    click(1180, 113)
    click(1114, 193)
    wait_meter_scope(page, True)
    click(978, 193)
    wait_meter_scope(page, False)
    click(1100, 273)
    subject(.0225)
    click(1100, 113)
    subject(.045)
    assert save() == data, 'reset did not restore the original source and selection'
    click(1235, 64)
    click(1180, 113)
    wait_meter_scope(page, False)
    click(1080, 193)
    wait_meter_scope(page, True)
    click(1100, 273)
    subject(.09)
    click(1212, 113)
    edited = save()
    assert len(edited) == len(data) and edited.startswith(header) and edited.endswith(mask)
    for i, (r, g, b, a) in enumerate(struct.iter_unpack('<4f', edited[len(header):-len(mask)])):
        col = (i % 128) // 32
        if col < 2:
            assert abs(r - (.09, .27)[col]) < 1e-6 and r == g == b and a == 1, (i, r, g, b, a)
        else:
            at = len(header) + i * 16
            assert edited[at:at+16] == data[at:at+16], f'changed unselected pixel {i}'
    click(1157, 23)
    subject(.045)
    assert save() == data, 'meter edit was not reversible in one undo'
    print('Chromium: opposite meter trials, reset, feathered commit and byte-exact undo OK')


def verify_wavelet_luma(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=15000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def card(name, value):
        return f'{name:<8}= {value:>20}'.encode('ascii').ljust(80, b' ')

    with TemporaryDirectory(prefix='darkroom-luma-wave-') as directory:
        src = Path(directory) / 'ripples.fits'
        w, h = 192, 144
        header = b''.join([card('SIMPLE', 'T'), card('BITPIX', '-32'), card('NAXIS', 2),
                           card('NAXIS1', w), card('NAXIS2', h), b'END']).ljust(2880, b' ')
        # Deterministic texture with gradients, fine ripples and a sharp limb.
        pixels = [0.25 + 0.17 * (x >= 96) + 0.13 * math.sin(x * .46 + .2 * y)
                  + 0.04 * math.cos(x * .12 - y * .9) + 0.003 * ((x * 13 + y * 7) % 17)
                  for y in range(h) for x in range(w)]
        data = struct.pack(f'>{len(pixels)}f', *pixels)
        src.write_bytes(header + data.ljust((len(data) + 2879) // 2880 * 2880, b'\0'))
        with page.expect_file_chooser(timeout=10000) as opened:
            click(562, 24)
        opened.value.set_files(src)
        probe = """() => {
            const ctx = document.querySelector('canvas').getContext('2d');
            const p = ctx.getImageData(300, 355, 240, 1).data;
            if (!p.every((v, i) => i % 4 !== 0 || (v === p[i+1] && v === p[i+2] && v > 40))) return [];
            return Array.from(p.filter((_, i) => i % 4 === 0));
        }"""
        page.wait_for_function(f'() => ({probe})().length === 240', timeout=12000)
        original = page.evaluate(probe)
        base = save()
        assert struct.unpack_from('<8s5IB', base) == (b'DRKDOC01', 3, w, h, 0, 1, 0)
        click(1180, 64)   # Detail
        click(1106, 175)  # Lunar preset
        click(995, 216)   # Trial
        changed = f'old => ({probe})().filter((v,i) => v !== old[i]).length > 60'
        page.wait_for_function(changed, arg=original, timeout=9000)
        trial = page.evaluate(probe)
        click(1104, 216)  # Cancel the draft
        page.wait_for_function(f'old => JSON.stringify(({probe})()) === JSON.stringify(old)', arg=original)
        assert save() == base, 'trial or cancel persisted pixels'
        click(1213, 216)  # Commit the same settings
        page.wait_for_function(changed, arg=original, timeout=9000)
        assert page.evaluate(probe) == trial, 'commit differs from full-sized preview'
        result = save()
        assert len(result) == len(base) and result != base
        click(1157, 23)
        page.wait_for_function(f'old => JSON.stringify(({probe})()) === JSON.stringify(old)', arg=original)
        assert save() == base, 'one undo did not restore the full document'
        if binary:
            source = Path(directory) / 'source.darkroom'
            target = Path(directory) / 'edited.darkroom'
            source.write_bytes(base)
            subprocess.run([str(binary.resolve()), 'wavelet-luma', str(target), str(source),
                            '0.24,0.48,0.36,0.16,0.05,0', '0.30,0.10,0,0,0,0', '1'],
                           check=True, timeout=40)
            assert target.read_bytes() == result, 'Web and native lunar presets disagree'
        print('Chromium: lunar trial, cancel, application and single-step undo verified')


def verify_stamp(page, binary):
    def frame():
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def click(x, y):
        page.mouse.click(x, y)
        frame()

    def save():
        with page.expect_download(timeout=15000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    # Use a single straight event segment; no dependence on pointer coalescing.
    def start():
        page.mouse.move(591, 474)
        page.mouse.down()
        page.mouse.move(675, 474)
        frame()

    width, height = 1440, 960
    original = save()
    assert struct.unpack_from('<8s5IB', original) == (b'DRKDOC01', 3, width, height, 0, 1, 0)
    click(1010, 64)
    click(1228, 113)
    click(203, 194)
    # Match both arms of the antialiased cyan cross, not the nominal paint
    # color: a 1.4-pixel stroke only partly covers adjacent pixel rows.
    marker = """() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const row = ctx.getImageData(192, 183, 23, 23).data;
        const bins = Array(4).fill(0);
        for (let i = 0; i < row.length; i += 4) {
            const x = (i / 4) % 23 - 11, y = Math.floor(i / 92) - 11;
            const r = row[i], g = row[i+1], b = row[i+2];
            if (g < 150 || 1.8 * r >= g || b >= g || b < 0.82 * g) continue;
            if (Math.abs(x) <= 2 && Math.abs(y) >= 3) bins[y > 0 ? 0 : 1]++;
            if (Math.abs(y) <= 2 && Math.abs(x) >= 3) bins[x > 0 ? 2 : 3]++;
        }
        return bins.every(n => n >= 4);
    }"""
    assert page.evaluate(marker), 'missing source marker'
    assert page.evaluate("window.dispatchEvent(new Event('beforeunload', {cancelable:true}))"), 'sampling is not an edit'
    assert save() == original, 'source sampling changed the project'
    start()
    page.keyboard.press('Escape')
    page.mouse.up()
    frame()
    assert page.evaluate(marker) and save() == original, 'cancelled stamp modified the project'
    sample = "Array.from(document.querySelector('canvas').getContext('2d').getImageData(622,470,8,8).data)"
    before = page.evaluate(sample)
    start()
    page.mouse.up()
    page.wait_for_function(f'v => ({marker})() && {sample}.some((x,i) => x !== v[i])', arg=before, timeout=12000)
    edited = save()
    assert edited != original and len(edited) == len(original)
    # The fixture fills a 906 × 604 image rectangle at this viewport. Verify
    # a full-hardness center and the whole soft edge, not only the overlay.
    pixels = len(original) - 16 * width * height
    def raw(project, x, y):
        start = pixels + (y * width + x) * 16
        return project[start:start + 16]
    assert raw(edited, 925, 616) == raw(original, 308, 171)
    assert raw(edited, 1058, 616) == raw(original, 441, 171)
    assert raw(edited, 987, 645) == raw(original, 987, 645)
    if binary:
        with TemporaryDirectory(prefix='darkroom-stamp-') as tmp:
            src, out = Path(tmp) / 'source.darkroom', Path(tmp) / 'edited.darkroom'
            src.write_bytes(original)
            subprocess.run([str(binary.resolve()), 'stamp', str(out), str(src),
                            '308', '171', '25', '0.65', '1', '925', '616', '1058', '616'],
                           check=True, timeout=45)
            assert out.read_bytes() == edited, 'native and Web stamp projects differ'
    click(1157, 23)
    page.wait_for_function(f'v => {sample}.every((x,i) => x === v[i])', arg=before, timeout=12000)
    assert save() == original, 'stroke undo did not restore original pixels'
    print('Chromium: clone source, cancelled and committed drag, exact undo verified')


def verify_color_selection(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    # The upper gray swatch touches the lower right one only at a corner.
    # A separate gray swatch at lower left tests the global match.
    data = range_fixture()
    with page.expect_file_chooser(timeout=10000) as opened:
        click(562, 24)
    opened.value.set_files({'name': 'islands.darkroom', 'mimeType': 'application/octet-stream', 'buffer': data})
    def wait_tint(red):
        page.wait_for_function("""red => {
            const ctx = document.querySelector('canvas').getContext('2d');
            return ctx.getImageData(802, 235, 1, 1).data[0] === red;
        }""", arg=red, timeout=9000)

    wait_tint(120)
    click(1010, 64)  # Tools
    click(1095, 304)  # Color range
    click(560, 235)  # Sample upper gray in image space
    assert save() == data, 'color sampling is not an edit'
    for x, scope, gray in [(1210, 'connected', {2}), (1095, 'all', {2, 4, 7})]:
        click(x, 113)
        wait_tint(71)
        doc = save()
        mask = b''.join(struct.pack('<f', float(y//32*4 + col//32 in gray))
                        for y in range(64) for col in range(128))
        assert doc == data[:-len(mask)] + mask, f'{scope}: unexpected mask, metadata or pixels'
        if binary:
            with TemporaryDirectory(prefix='darkroom-islands-') as tmp:
                src, dst = Path(tmp) / 'original.darkroom', Path(tmp) / 'result.darkroom'
                src.write_bytes(data)
                subprocess.run([str(binary.resolve()), 'color-range', str(dst), str(src), scope,
                                '72', '11', '0.06', '0.04', 'select'], check=True, timeout=30)
                assert dst.read_bytes() == doc, f'{scope}: native and browser selections differ'
        click(1157, 24)
        wait_tint(120)
        assert save() == data, 'undo did not restore the original feathered selection'
    print('Chromium: read-only color sample, separate islands, four-connected wand and exact undo OK')
    verify_layer_selection(page, binary, click, save, wait_tint)


def verify_layer_selection(page, binary, click, save, wait_tint):
    # A disabled mask, raw alpha and the incoming selection have different values.
    # Measure the upper right square. Other squares verify fractional products.
    alphas = (0, .25, .5, 1, 1, .5, .25, .75)
    masks = (.25, 1, .5, 0, .5, .25, .75, 1)
    cells = [y//32*4+x//32 for y in range(64) for x in range(128)]
    n = len(cells)
    def weights(values):
        return struct.pack(f'<{n}f', *(values[i] for i in cells))

    header = struct.pack('<8s5IB', b'DRKDOC01', 3, 128, 64, 0, 1, 1)
    header += struct.pack('<I1sBfBBBBI', 1, b'L', 1, 1., 0, 0, 1, 0, n)
    header += weights(masks) + struct.pack('<20f', *([0, .25, .5, .75, 1] * 4))
    header += b''.join(struct.pack('<4f', .25, .5, .75, alphas[i]) for i in cells)
    data = header + weights([.5] * 8)
    with page.expect_file_chooser(timeout=10000) as opened:
        click(562, 24)
    opened.value.set_files({'name': 'channels.darkroom', 'mimeType': 'application/octet-stream', 'buffer': data})
    wait_tint(104)
    click(1061, 64)  # Layers
    click(966, 113)  # Layer selection
    assert save() == data, 'opening the channel panel modified the project'
    alpha = header + weights(alphas)
    product = header + weights([a * b for a, b in zip(alphas, masks)])
    click(1095, 113)  # Raw alpha
    wait_tint(137)
    assert save() == alpha, 'alpha must not include the disabled mask'
    click(1140, 154)  # Intersect
    click(1210, 113)  # Stored mask
    wait_tint(71)
    assert save() == product, 'mask intersection changed layer bytes or weights'
    for red, expected in [(137, alpha), (104, data)]:
        click(1157, 24)
        wait_tint(red)
        assert save() == expected, 'channel undo failed to restore the prior selection'
    if binary:
        with TemporaryDirectory(prefix='darkroom-channels-') as tmp:
            source = Path(tmp) / 'initial.darkroom'
            source.write_bytes(data)
            for kind, mode, expected in [('alpha', 'select', alpha), ('mask', 'intersect', product)]:
                dst = Path(tmp) / f'{kind}.darkroom'
                subprocess.run([str(binary.resolve()), 'layer-select', str(dst), str(source), kind, mode],
                               check=True, timeout=30)
                assert dst.read_bytes() == expected, f'native and browser differ for {kind}'
                source = dst
    print('Chromium: raw layer alpha, disabled mask, full-resolution product and two undos OK')


def verify_gradient(page, binary):
    def frame():
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def click(x, y):
        page.mouse.click(x, y)
        frame()

    def save():
        with page.expect_download(timeout=15000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def dirty():
        return page.evaluate("!window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")

    def drag(start, end, cancel=False):
        page.mouse.move(*start)
        page.mouse.down()
        page.mouse.move(*end, steps=5)
        frame()
        if cancel:
            page.keyboard.press('Escape')
        page.mouse.up()
        frame()

    w, h = 1440, 960
    baseline = save()
    assert struct.unpack_from('<8s5IB', baseline) == (b'DRKDOC01', 3, w, h, 0, 1, 0)
    click(1010, 64)  # Tools
    click(1059, 113)  # Gradient selection
    drag((430, 220), (430, 560), cancel=True)
    assert not dirty() and save() == baseline, 'cancelled gradient changed project'
    drag((430, 220), (430, 560))
    page.wait_for_function("() => !window.dispatchEvent(new Event('beforeunload', {cancelable:true}))", timeout=8000)
    ramp = save()
    assert ramp[28] == 1 and ramp[29:len(baseline)] == baseline[29:]
    assert len(ramp) == len(baseline) + 4*w*h
    def weight(project, x, y):
        return struct.unpack_from('<f', project, len(baseline) + 4*(y*w+x))[0]
    assert weight(ramp, 0, 0) == 1 and weight(ramp, w-1, h-1) == 0
    assert 0.4 < weight(ramp, 0, h//2) == weight(ramp, w-1, h//2) < 0.6
    click(1157, 23)
    assert save() == baseline, 'drag did not undo exactly'
    click(995, 229)  # Upper preset
    upper = save()
    assert upper[28] == 1 and upper[29:len(baseline)] == baseline[29:]
    assert weight(upper, 1, 319) == 1 and weight(upper, 1, 640) == 0
    click(1225, 190)  # Subtract
    click(1205, 229)  # Center preset
    cut = save()
    assert cut[28] == 1 and cut[29:len(baseline)] == baseline[29:]
    assert weight(cut, 720, 480) == 0 and weight(cut, 10, 480) == weight(upper, 10, 480)
    if binary:
        with TemporaryDirectory(prefix='darkroom-ramp-') as tmp:
            src = Path(tmp) / 'source.darkroom'
            src.write_bytes(baseline)
            for name, coords, op, expected in [('linear', (720,319,720,640), 'select', upper),
                                               ('radial', (720,480,720,0), 'subtract', cut)]:
                out = Path(tmp) / (name+'.darkroom')
                subprocess.run([str(binary.resolve()), 'gradient', str(out), str(src), name,
                                *map(str, coords), op], check=True, timeout=45)
                assert out.read_bytes() == expected, f'Web/native gradient mismatch: {name}'
                src = out
    click(1157, 23)
    assert save() == upper, 'subtraction changed the prior selection'
    print('Chromium: cancelled gesture, linear drag, preset and radial subtraction, exact undo OK')


def verify_rgb_alignment(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=15000) as result:
            click(680, 22)
        return result.value.path().read_bytes()

    # A 2D field of Gaussian stars, with translated channels synthesized
    # directly from the green reference, never via the production interpolator.
    def card(name, value):
        return f'{name:<8}= {value:>20}'.encode('ascii').ljust(80, b' ')

    w, h = 192, 144
    header = b''.join([card('SIMPLE', 'T'), card('BITPIX', '-32'), card('NAXIS', '3'),
                       card('NAXIS1', w), card('NAXIS2', h), card('NAXIS3', 3), b'END']).ljust(2880, b' ')
    points = [(96,72), (39,94), (108,32), (55,112), (117,64), (158,85), (68,48), (139,114)]
    green = [[.01 + sum(.8 * math.exp(-((x-u)**2+(y-v)**2)/5.5) for u, v in points)
              for x in range(w)] for y in range(h)]
    data = b''.join(struct.pack('>f', green[(y-dy) % h][(x-dx) % w])
                    for dx, dy in [(3,-2), (0,0), (-2,1)] for y in range(h) for x in range(w))
    with TemporaryDirectory(prefix='darkroom-rgb-') as folder:
        src = Path(folder) / 'rgb.fits'
        src.write_bytes(header+data.ljust((len(data)+2879)//2880*2880, b'\0'))
        click(1124, 65)
        with page.expect_file_chooser(timeout=8000) as pick:
            click(1014, 166)
        pick.value.set_files(src)
        patch = "Array.from(document.querySelector('canvas').getContext('2d').getImageData(445,335,65,65).data)"
        page.wait_for_function(f'() => {patch}.some((v,i,a) => i%4===1 && v>200 && a[i-1]<130)', timeout=15000)
        original = save()
        assert struct.unpack_from('<8s5IB', original) == (b'DRKDOC01', 3, w, h, 0, 1, 0)
        before = page.evaluate(patch)
        click(1214, 207)  # RGB alignment
        click(1100, 113)  # Measure, without editing
        aligned = f'() => {patch}.every((v,i,a) => i%4===3 || Math.abs(v-a[i-i%4+1]) <= 1)'
        page.wait_for_function(aligned, timeout=20000)
        assert page.evaluate(f'{patch}.some((v,i) => i%4===1 && v>200)')
        click(1100, 179)  # Cancel the preview
        page.wait_for_function(f'v => {patch}.every((x,i) => x === v[i])', arg=before, timeout=10000)
        assert save() == original, 'RGB preview changed the project'
        click(1214, 179)  # Commit the measured offsets
        page.wait_for_function(aligned, timeout=15000)
        committed = save()
        assert committed != original and len(committed) == len(original)
        offset = len(committed) - 16*w*h
        for y in range(3,h-3):
            for x in range(3,w-3):
                k = offset + 16*(y*w+x)
                rgb = struct.unpack_from('<4f', committed, k)
                assert rgb == (struct.unpack_from('<f', original, k+4)[0],)*3+(1.,)
        if binary:
            project, expected = Path(folder)/'original.darkroom', Path(folder)/'expected.darkroom'
            project.write_bytes(original)
            subprocess.run([binary.resolve(), 'rgb-align', expected, project, '-3','2','2','-1'],
                           timeout=45, check=True)
            assert expected.read_bytes() == committed, 'Web auto differs from manual native reference'
        click(1157, 23)
        page.wait_for_function(f'v => {patch}.every((x,i) => x === v[i])', arg=before, timeout=10000)
        assert save() == original, 'RGB undo changed original bytes'
        print('Chromium: RGB auto, cancel, native pixel equality and exact undo OK')


def verify_stars(page, binary):
    def click(x,y):
        page.mouse.click(x,y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=15000) as result:
            click(680,22)
        return result.value.path().read_bytes()

    def card(name, value):
        return f'{name:<8}= {value:>20}'.encode('ascii').ljust(80,b' ')

    with TemporaryDirectory(prefix='darkroom-stars-') as temp:
        src = Path(temp)/'points.fits'
        w,h=192,144
        points=[(28,35),(154,104),(61,92)]
        header = b''.join([card('SIMPLE','T'),card('BITPIX','-32'),card('NAXIS','2'),
                           card('NAXIS1',w),card('NAXIS2',h),b'END']).ljust(2880,b' ')
        data = bytearray()
        for y in range(h):
            for x in range(w):
                value = 1080 + x*2 + y
                for cx,cy in points:
                    value += 700*math.exp(-((x-cx)**2+(y-cy)**2)/3.125)
                data += struct.pack('>f', 5000 if (x,y)==(84,46) else value)
        src.write_bytes(header+data.ljust((len(data)+2879)//2880*2880,b'\0'))
        click(1124,65)  # Astronomy
        with page.expect_file_chooser(timeout=8000) as pick:
            click(1014,166)
        pick.value.set_files(src)
        pixel = "Array.from(document.querySelector('canvas').getContext('2d').getImageData(330,360,1,1).data)"
        page.wait_for_function(f'() => {{let p={pixel}; return p[0]===p[1] && p[1]===p[2] && p[0]>25;}}',timeout=12000)
        initial=page.evaluate(pixel)
        original=save()
        assert struct.unpack_from('<8s5IB',original)==(b'DRKDOC01',3,w,h,0,1,0)
        click(1100,207)  # Star selection
        click(1021,207)  # Select stars
        page.wait_for_function(f'v => {pixel}[1] < v*.65',arg=initial[1],timeout=10000)
        positive=save()
        click(1186,207)  # Protect stars
        page.wait_for_function(f'v => {pixel}[1] === v',arg=initial[1],timeout=10000)
        sky=save()
        for content in (positive,sky):
            assert content[28]==1 and len(content)==len(original)+4*w*h
            assert content[29:len(original)]==original[29:]
        weights=struct.unpack_from(f'<{w*h}f',positive,len(original))
        reverse=struct.unpack_from(f'<{w*h}f',sky,len(original))
        assert all(weights[y*w+x]==1 for x,y in points)
        assert weights[46*w+84]==0 and 0.48<weights[35*w+32]<0.52
        assert all(abs(a+b-1)<1e-7 for a,b in zip(weights,reverse))
        click(1157,23)
        assert save()==positive
        # Reuse the same soft star mask for each operation. Compare every weight
        # to an independent five-by-five disk, including pixels near the edges.
        click(1010,64)  # Tools
        click(1139,113)  # Refine selection, default 2 px
        disk = [(dx,dy) for dy in range(-2,3) for dx in range(-2,3) if dx*dx+dy*dy<=4]
        base = Path(temp)/'points.darkroom'
        base.write_bytes(positive)
        for operation, x in [('expand',1010),('contract',1110),('rim',1220)]:
            click(x,224)
            result = save()
            assert result[:len(original)] == positive[:len(original)], f'{operation}: source changed'
            assert len(result) == len(positive), f'{operation}: missing selection'
            actual = struct.unpack_from(f'<{w*h}f',result,len(original))
            for i, value in enumerate(actual):
                row,col = divmod(i,w)
                samples = [weights[i+dy*w+dx] for dx,dy in disk
                           if 0<=col+dx<w and 0<=row+dy<h]
                expected = {'expand':max(samples), 'contract':min(samples),
                            'rim':weights[i]-min(samples)}[operation]
                assert abs(value-expected)<1e-7, (operation,col,row,expected,value)
            if binary:
                target = Path(temp)/(operation+'.darkroom')
                subprocess.run([str(binary.resolve()),'refine',str(target),str(base),operation,'2'],
                               check=True,timeout=40)
                assert result == target.read_bytes(), f'{operation}: Web/native document mismatch'
            click(1157,23)
            assert save() == positive, f'{operation}: selection undo was not exact'
        print('Chromium: all three circular selection edits and exact undo verified')
        click(1157,23)
        assert save()==original
        if binary:
            base = Path(temp)/'original.darkroom'
            base.write_bytes(original)
            for operation,expected in [('select',positive),('protect',sky)]:
                target = Path(temp)/(operation+'.darkroom')
                subprocess.run([str(binary.resolve()),'stars',str(target),str(base),'5','3','2',operation],check=True,timeout=40)
                assert target.read_bytes()==expected, f'Web/native stars mismatch: {operation}'
        print('Chromium: star selection, impulse rejection, protection, two undo steps verified')


def verify_luminosity(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=15000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    sample = "Array.from(document.querySelector('canvas').getContext('2d').getImageData(400,320,1,1).data)"
    original = page.evaluate(sample)
    baseline = save()
    assert struct.unpack_from('<8s5IB', baseline) == (b'DRKDOC01', 3, 1440, 960, 0, 1, 0)
    click(1010, 64)   # Tools
    click(979, 113)   # Luminosity, initially highlights
    click(1014, 245)  # Create
    page.wait_for_function(f'v => {sample}[1] < v * .65 && {sample}[1] > v * .45', arg=original[1], timeout=8000)
    selected = save()
    n = 1440 * 960 * 4
    assert len(selected) == len(baseline) + n and selected[28] == 1
    assert selected[29:-n] == baseline[29:], 'range selection changed the source layer'
    click(1061, 64)   # Layers
    click(1015, 215)  # Show selection
    page.wait_for_function(f'() => {sample}[1] < 25', timeout=8000)
    masked = save()
    assert len(masked) == len(selected) and masked[28] == 0
    offset = 29 + 4 + struct.unpack_from('<I', baseline, 29)[0]
    assert struct.unpack_from('<BBI', masked, offset+7) == (1, 1, n//4)
    assert masked[offset+13:offset+13+n] == selected[-n:]
    assert masked[offset+13+n:] == baseline[offset+13:]
    click(1099, 296)  # Load mask back as a selection
    loaded = save()
    assert loaded[28] == 1 and loaded[29:] == masked[29:] + selected[-n:]
    click(1157, 24)
    assert save() == masked, 'undo of mask load failed'
    click(1157, 24)
    assert save() == selected, 'undo of mask creation failed'
    click(1157, 24)
    page.wait_for_function(f'v => {sample}.every((n,i) => n === v[i])', arg=original, timeout=8000)
    assert save() == baseline, 'selection changed the original project'
    if binary:
        with TemporaryDirectory(prefix='darkroom-tones-') as tmp:
            source = Path(tmp) / 'source.darkroom'
            source.write_bytes(baseline)
            for operation, expected in [('select', selected), ('reveal', masked)]:
                destination = Path(tmp) / (operation+'.darkroom')
                subprocess.run([str(binary.resolve()), 'luma', str(destination), str(source),
                                '0.70', '1', '0.15', operation], check=True, timeout=45)
                assert destination.read_bytes() == expected, f'Web/native luminosity {operation} mismatch'
    print('Chromium: luminosity range, editable mask, reloading and three exact undo steps')


def verify_gif_worker(page, binary):
    """Exercise the real file action, frame fidelity and recovery after a worker load error."""
    width, height = 384, 216
    count = width * height
    data = bytearray(struct.pack('<8s5IB', b'DRKDOC01', 3, width, height, 3, 4, 0))
    for i, rgb in enumerate(((1, 0, 0), (0, 0, 1), (0, 0.5, 0), (1, 1, 0))):
        mask = i in (2, 3)
        data += struct.pack('<I1sBfBBBBI', 1, bytes([65+i]), i != 1, 0.7 if i == 2 else 1.0,
                            0, 0, mask, i == 2, count if mask else 0)
        if mask:
            data += struct.pack('<ff', 0.25, 0.5) * (count // 2)
        knots = [0, 0.25, 0.5, 0.75, 1] * 4
        if i == 2:
            knots[12] = 0.62
        data += struct.pack('<20f', *knots)
        data += struct.pack('<4f', *rgb, 0.9 if i == 2 else 1.0) * count
    workers, downloads = [], []
    page.on('worker', lambda worker: workers.append(worker.url))
    page.on('download', lambda item: downloads.append(item))
    with TemporaryDirectory(prefix='darkroom-gif-') as folder:
        path = Path(folder) / 'layers.darkroom'
        path.write_bytes(data)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')
        with page.expect_file_chooser(timeout=5000) as picker:
            page.mouse.click(565, 24)
        picker.value.set_files(path)
        page.wait_for_function("""() => {
            const p = document.querySelector('canvas').getContext('2d').getImageData(460,380,1,1).data;
            return p[0] > 248 && p[1] > 248 && p[2] < 8;
        }""", timeout=12000)
        page.mouse.click(1243, 72)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')
        with page.expect_download(timeout=20000) as saved:
            page.mouse.click(1080, 655)
        actual = saved.value.path().read_bytes()
        assert saved.value.suggested_filename.lower().endswith('.gif') and actual[:3] == b'GIF'
        assert workers, 'GIF was exported without a Web Worker'
        assert len(workers) == 1 and len(downloads) == 1, (workers, len(downloads))
        if binary:
            target = Path(folder) / 'native.gif'
            subprocess.run([str(binary), 'animate', str(target), str(path), '100'], check=True)
            assert target.read_bytes() == actual, 'Web and native GIF differ'
        assert path.read_bytes() == data
        page.wait_for_function('() => window.dispatchEvent(new Event("beforeunload",{cancelable:true}))')
        # Block only worker startup; an error must not download or strand the busy guard.
        page.route(workers[0], lambda route: route.abort())
        with page.expect_event('requestfailed', predicate=lambda r: r.url == workers[0], timeout=8000):
            page.mouse.click(1080, 655)
        page.wait_for_function('() => window.dispatchEvent(new Event("beforeunload",{cancelable:true}))', timeout=6000)
        assert len(downloads) == 1, 'failed export published a file'
        page.unroute(workers[0])
        with page.expect_download(timeout=20000) as retry:
            page.mouse.click(1080, 655)
        assert retry.value.path().read_bytes() == actual
        with page.expect_download(timeout=15000) as project:
            page.mouse.click(680, 22)
        assert project.value.path().read_bytes() == data, 'GIF changed masks, curves or layer order'
        print('Chromium: worker GIF, recovery after load failure and unchanged project OK')


def verify_layer_edits(page, binary):
    # The captured preview must be driven by the red curve alone. Keep the
    # cursor away from the sample when reading mask coverage.
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    sample = "Array.from(document.querySelector('canvas').getContext('2d').getImageData(500,400,1,1).data)"
    original = page.evaluate(sample)
    def protected():
        return page.evaluate("!window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")
    assert not protected(), 'clean document should allow leaving'
    click(1005, 152)  # Curves: first of three equal-width buttons above the histogram
    click(1056, 340)  # Red
    click(1054, 415)  # Lift
    click(1006, 480)  # Preview
    page.wait_for_function(f'v => {sample}[0] > v', arg=original[0], timeout=10000)
    adjusted = page.evaluate(sample)
    assert adjusted[1:] == original[1:], (original, adjusted)
    click(1189, 480)  # Commit the draft
    click(1010, 63)   # Tools
    click(1057, 191)  # Mask brush
    click(500, 400)
    click(1060, 64)  # Layers
    page.wait_for_function(f'v => {sample}[1] < v', arg=original[1], timeout=10000)
    masked = page.evaluate(sample)
    assert protected(), 'dirty document would be lost on reload'
    # A dismissed browser reload must leave the live image in place.
    with page.expect_event('dialog', timeout=6000) as leaving:
        page.evaluate('() => { setTimeout(() => location.reload(), 10); }')
    dialog = leaving.value
    assert dialog.type == 'beforeunload', dialog.type
    dialog.dismiss()
    assert page.evaluate(sample) == masked and protected(), 'cancelled navigation lost edits'
    for _ in range(2):
        click(562,24)  # Open cannot reuse the previous confirmation
        assert not page.locator('input[type=file]').count()
        with page.expect_file_chooser(timeout=5000) as confirmed:
            click(870,748)  # Explicit discard and open
        confirmed.value.element.dispatch_event('cancel')
        assert not page.locator('input[type=file]').count()
        assert page.evaluate(sample) == masked and protected(), 'cancelled picker discarded edits'
    print('Chromium: dismissed reload and repeated dirty picker cancellation preserved edits')
    with page.expect_download(timeout=15000) as exported:
        page.mouse.click(1245, 22)
    assert exported.value.path().stat().st_size > 0 and protected(), 'image export cleared dirty edits'
    click(977, 215)  # Bypass
    page.wait_for_function(f'v => {sample}.every((n,i) => n === v[i])', arg=adjusted, timeout=10000)
    click(977, 215)  # Enable
    page.wait_for_function(f'v => {sample}.every((n,i) => n === v[i])', arg=masked, timeout=10000)
    with page.expect_download(timeout=15000) as project:
        click(680, 22)
    project_bytes = project.value.path().read_bytes()
    assert not protected(), 'project save did not clear the navigation guard'
    with page.expect_download(timeout=15000) as photo:
        click(1245, 22)
    assert not protected(), 'photo export marked the saved project dirty'
    assert struct.unpack_from('<8sIII', project_bytes) == (b'DRKDOC01', 3, 1440, 960)
    assert project_bytes[28] == 0, 'fixture should have no selection'
    flags = 33 + struct.unpack_from('<I', project_bytes, 29)[0] + 7
    count = 1440 * 960
    assert struct.unpack_from('<BBI', project_bytes, flags) == (1, 1, count)
    knots = struct.unpack_from('<20f', project_bytes, flags + 6 + 4 * count)
    assert knots[2] == knots[12] == knots[17] == 0.5 and abs(knots[7] - 0.54) < 1e-6
    png = photo.value.path().read_bytes()
    assert png[16:26] == struct.pack('>IIBB', 1440, 960, 16, 6)
    if binary is not None:
        with TemporaryDirectory(prefix='darkroom-cross-') as folder:
            source = Path(folder) / 'web.darkroom'
            source.write_bytes(project_bytes)
            for ext, expected in [('png', png), ('darkroom', project_bytes)]:
                output = Path(folder) / ('native.' + ext)
                subprocess.run([str(binary.resolve()), 'convert', str(output), str(source)], check=True, timeout=45)
                assert output.read_bytes() == expected, f'Web/native {ext} mismatch'
        print('Web to native: editable masks, RGB curves, project and PNG16 byte equality OK')
    # Crop a masked layer, not just a flat image. Saving and undo must work
    # at the same precision as a native crop of the original Web project.
    click(1124, 65)
    canvas_sample = """() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        return [[440,360],[600,360],[680,440]].map(([x,y]) =>
            Array.from(ctx.getImageData(x,y,8,8).data));
    }"""
    original_canvas = page.evaluate(canvas_sample)
    click(1182, 301)
    page.wait_for_function(f"""baseline => {{
        const current = ({canvas_sample})();
        return current.every((patch, i) =>
            patch.some((value, j) => value !== baseline[i][j]));
    }}""", arg=original_canvas, timeout=10000)
    with page.expect_download(timeout=15000) as saved_crop:
        click(680, 22)
    cropped = saved_crop.value.path().read_bytes()
    width, height = struct.unpack_from('<II', cropped, 12)
    assert width <= 1440 and height <= 960 and 0 < width * height < 1440 * 960
    assert not protected()
    if binary is not None:
        with TemporaryDirectory(prefix='darkroom-trim-') as folder:
            source = Path(folder) / 'web.darkroom'
            output = Path(folder) / 'cropped.darkroom'
            source.write_bytes(project_bytes)
            subprocess.run([str(binary.resolve()), 'trim', str(output), str(source)], check=True, timeout=45)
            assert output.read_bytes() == cropped, 'Web/native full-coverage crop mismatch'
    click(1157, 24)
    page.wait_for_function(f"""baseline => {{
        const current = ({canvas_sample})();
        return current.every((patch, i) =>
            patch.every((value, j) => value === baseline[i][j]));
    }}""", arg=original_canvas, timeout=10000)
    with page.expect_download(timeout=15000) as restored:
        click(680, 22)
    assert restored.value.path().read_bytes() == project_bytes, 'undo changed the masked project'
    print(f'Chromium: maximum opaque crop {width}x{height}; undo restored original bytes')


def frame_report(page, winners, scope='full', manual=False):
    """Read all committed rows, not just the visible page or pending checks."""
    with page.expect_download(timeout=12000) as event:
        page.mouse.click(1224, 153)
    assert event.value.suggested_filename == 'Darkroom-Stack.csv'
    data = event.value.path().read_bytes()
    assert data.startswith(b'\xef\xbb\xbf') and data.endswith(b'\r\n')
    parser = csv.DictReader(io.StringIO(data.decode('utf-8-sig'), newline=''), strict=True)
    assert parser.fieldnames == ('layer name decision quality_pct reference dx_px dy_px '
                                 'rotation_deg registration method scope selection keep_fraction').split()
    rows = list(parser)
    assert [int(row['layer']) for row in rows] == list(range(1, 9))
    for i, row in enumerate(rows, 1):
        assert row['decision'] == ('used' if i in winners else 'excluded' if manual else 'below_cut')
        assert row['reference'] == '0' and row['registration'] == 'none'
        assert row['dx_px'] == row['dy_px'] == row['rotation_deg'] == ''
        assert row['selection'] == ('manual' if manual else 'auto')
        assert row['scope'] == scope and row['keep_fraction'] == ('' if manual else '0.5')
        assert None not in row and row['method'] == 'sigma'
        if scope == 'full':
            assert row['name'] == f'sequence.ser · {i}' and float(row['quality_pct']) == 12.5 * i
    return data


def verify_subject_stack(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def save():
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        return saved.value.path().read_bytes()

    def wait_pixel(y, value):
        page.wait_for_function("""([y, value]) => {
            const ctx = document.querySelector('canvas').getContext('2d');
            return ctx.getImageData(473, y, 1, 1).data[0] === value;
        }""", arg=[y, value], timeout=10000)

    def texture(top):
        return bytes(255 if (x + y) % 2 == 0 and (y < 20) == top else 16
                     for y in range(64) for x in range(64))

    # Four copies of each pattern: all lower-region frames win globally,
    # but only the upper-region frames win with the feathered sky selection.
    upper, lower = texture(True), texture(False)
    header = struct.pack('<14s7I', b'LUCAM-RECORDER', 0, 0, 0, 64, 64, 8, 8).ljust(178, b'\0')
    with TemporaryDirectory(prefix='subject-stack-') as folder:
        src = Path(folder) / 'texture.ser'
        src.write_bytes(header + (upper + lower) * 4)
        click(1124, 65)  # Astronomy
        click(993, 207)  # SER range
        with page.expect_file_chooser(timeout=5000) as opened:
            click(1090, 490)
        opened.value.set_files(src)
        wait_pixel(184, 71)
        plain = save()
        assert struct.unpack_from('<8s5IB', plain) == (b'DRKDOC01', 3, 64, 64, 7, 8, 0)
        click(993, 207)
        click(1010, 64)  # Tools
        click(1059, 113)  # Gradient selection
        click(995, 229)  # Upper preset
        wait_pixel(633, 86)
        selected = save()
        mask = selected[len(plain):]
        assert selected[:28] == plain[:28] and selected[28] == 1 and selected[29:len(plain)] == plain[29:]
        assert len(mask) == 64 * 64 * 4
        assert struct.unpack_from('<f', mask, 0)[0] == 1 and struct.unpack_from('<f', mask, len(mask) - 4)[0] == 0
        assert 0 < struct.unpack_from('<f', mask, 32*64*4)[0] < 1
        click(1124, 65)
        click(1227, 256)  # Registration off
        for y, expected in [(574, lower), (614, upper)]:
            click(1100, y)
            if expected is upper:
                wait_pixel(633, 36)
            result = save()
            assert struct.unpack_from('<8s5IB', result) == (b'DRKDOC01', 3, 64, 64, 8, 9, 1)
            assert result.endswith(mask), 'ranking changed the selection'
            rgba = b''.join(struct.pack('<4f', v/255, v/255, v/255, 1.0) for v in expected)
            assert result[-len(mask)-len(rgba):-len(mask)] == rgba, 'incorrect full-resolution winning frame'
            if expected is lower and binary is not None:
                native = Path(folder) / 'full.darkroom'
                subprocess.run([str(binary.resolve()), 'ser-stack', str(native), str(src),
                                '1', '8', 'siril', 'none', 'sigma', '0.5'], check=True, timeout=30)
                assert native.read_bytes() == result[:28] + b'\0' + result[29:-len(mask)]
            if expected is upper:
                frame_report(page, {1, 3, 5, 7}, 'selection')
                # Exclude three of four identical winners. Only the session report
                # should change; no new history entry or unsaved document.
                click(1155, 156)
                click(961, 273)  # Exclude 1
                click(961, 405)  # Exclude 3
                click(1213, 114)
                click(961, 273)  # Exclude 5
                click(1010, 182)
                page.wait_for_function("""() => {
                    const ctx = document.querySelector('canvas').getContext('2d');
                    return ctx.getImageData(940, 182, 1, 1).data[0] < 160 &&
                        window.dispatchEvent(new Event('beforeunload', {cancelable:true}));
                }""", timeout=10000)
                frame_report(page, {7}, 'selection', manual=True)
                assert page.evaluate("window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")
                assert save() == result, 'equivalent picks rewrote the document or soft mask'
                # Replace the remaining winner (#7) with #2. This previously
                # rejected frame contains detail outside the selection.
                click(1155, 156)
                click(961, 339)
                click(1213, 114)
                click(961, 405)
                click(1010, 182)
                wait_pixel(633, 86)
                frame_report(page, {2}, 'selection', manual=True)
                manual = save()
                outside = b''.join(struct.pack('<4f', v/255, v/255, v/255, 1.0) for v in lower)
                assert manual == result[:-len(mask)-len(rgba)] + outside + mask
                click(1157, 23)
                wait_pixel(633, 36)
                assert save() == result, 'undo must recover the regional stack and every soft weight'
            click(1157, 23)
            wait_pixel(633, 86)
            assert save() == selected, 'one undo must restore all eight layers and soft weights'
    print('Chromium: full vs selected frame ranking, all output pixels, preserved mask and byte-exact undo OK')


def verify_ser_window(page, binary):
    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    # The recording has many more frames than the whole-file decoder allows.
    # Instrument actual Blob calls to rule out accidentally reading it all.
    page.evaluate("""() => {
        window.serBytes = [];
        const read = Blob.prototype.arrayBuffer;
        Blob.prototype.arrayBuffer = function() {
            window.serBytes.push(this.size);
            return read.call(this);
        };
        window.restoreRead = () => { Blob.prototype.arrayBuffer = read; };
    }""")
    click(1124, 65)
    click(993, 207)
    with TemporaryDirectory(prefix='darkroom-ser-') as folder:
        src = Path(folder) / 'sequence.ser'
        header = struct.pack('<14s7I', b'LUCAM-RECORDER', 0, 0, 0, 32, 16, 16, 5000).ljust(178, b'\0')
        with src.open('wb') as out:
            out.write(header)
            for i in range(8):
                out.write(struct.pack('<H', (i + 1) * 4096) * 512)
            out.truncate(178 + 1024 * 5000)
        with page.expect_file_chooser(timeout=5000) as chosen:
            click(1090, 490)
        assert chosen.value.element.evaluate('e => e.accept === ".ser" && !e.multiple')
        chosen.value.set_files(src)
        page.wait_for_function("""() => {
            const rgba = document.querySelector('canvas').getContext('2d').getImageData(480,380,1,1).data;
            return [0,1,2].every(i => Math.abs(rgba[i] - 188) <= 2);
        }""", timeout=10000)
        assert page.evaluate('window.serBytes') == [178, 8192], page.evaluate('window.serBytes')
        page.evaluate('window.restoreRead()')
        assert not page.locator('input[type=file]').count()
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        project = saved.value.path().read_bytes()
        assert all(f'sequence.ser · {i}'.encode() in project for i in range(1, 9))
        if binary is not None:
            native = Path(folder) / 'selected.darkroom'
            subprocess.run([str(binary.resolve()), 'ser', str(native), str(src), '1', '8', 'siril'], check=True, timeout=30)
            assert native.read_bytes() == project, 'browser/native SER project mismatch'
        # These frames have constant luminance. With registration off, the
        # highest four are 5/16 through 8/16: their mean maps to sRGB 171.
        def wait_gray(value):
            page.wait_for_function("""v => {
                const p = document.querySelector('canvas').getContext('2d').getImageData(480, 380, 1, 1).data;
                return p[0] === v && p[1] === v && p[2] === v && p[3] === 255;
            }""", arg=value, timeout=10000)

        def entries():
            return page.evaluate("""() => {
                const crop = document.createElement('canvas');
                crop.width = 180;
                crop.height = 210;
                crop.getContext('2d').drawImage(document.querySelector('canvas'), 965, 245, 180, 210, 0, 0, 180, 210);
                return crop.toDataURL();
            }""")

        click(993, 207)  # Collapse the range controls
        click(1227, 256)  # Registration off
        click(1110, 574)  # Quality stack at the default 50%
        wait_gray(171)
        automatic = frame_report(page, {5, 6, 7, 8})
        assert not page.evaluate("window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")
        if binary is not None:
            report = Path(folder) / 'native.csv'
            subprocess.run([str(binary.resolve()), 'ser-stack', str(report), str(src), '1', '8',
                            'siril', 'none', 'sigma', '0.5'], check=True, timeout=30)
            assert report.read_bytes() == automatic
        first = entries()
        click(1213, 114)  # Next report page
        assert entries() != first, 'second report page still shows the first four frames'
        click(1100, 114)
        assert entries() == first, 'returning to the first page changed the frame report'
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        stacked = saved.value.path().read_bytes()
        assert len(stacked) > len(project) and all(f'sequence.ser · {i}'.encode() in stacked for i in range(1, 9))
        if binary is not None:
            expected = Path(folder) / 'stacked.darkroom'
            subprocess.run([str(binary.resolve()), 'ser-stack', str(expected), str(src),
                            '1', '8', 'siril', 'none', 'sigma', '0.5'], check=True, timeout=30)
            assert expected.read_bytes() == stacked, 'browser/native stack mismatch'
        def download(x=680):
            with page.expect_download(timeout=12000) as output:
                click(x, 22)
            return output.value.path().read_bytes()

        original_png = download(1245)
        assert original_png[16:25] == struct.pack('>IIB', 32, 16, 16)
        click(1155, 156)  # Manual selection
        click(1035, 273)  # Inspect original layer 1, before registration
        wait_gray(71)
        assert page.evaluate("window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")
        assert download() == stacked and download(1245) == original_png
        click(961, 273)  # Add layer 1 without changing the preview
        wait_gray(71)
        assert frame_report(page, {5, 6, 7, 8}) == automatic
        wait_gray(71)
        click(1213, 114)  # Moving to another page restores the composite
        wait_gray(171)
        click(961, 471)  # Drop layer 8
        assert frame_report(page, {5, 6, 7, 8}) == automatic
        assert download() == stacked, 'pending picks changed the document'
        click(1010, 182)  # Recombine 1, 5, 6 and 7
        wait_gray(165)
        frame_report(page, {1, 5, 6, 7}, manual=True)
        manual = download()
        # Sigma rejects layer 1 at each pixel, not as an input. Survivors
        # 5, 6 and 7 average to 6 x 4096 / 65535 in linear light.
        channel = 6 * 4096 / 65535
        pixels = struct.pack('<4f', channel, channel, channel, 1) * 512
        assert manual == stacked[:-len(pixels)] + pixels, 'unexpected sources, metadata or composite'
        click(1157, 23)
        wait_gray(171)
        assert download() == stacked, 'manual selection must undo to the automatic result'
        click(1157, 23)  # One undo restores all original layers and visibility
        wait_gray(188)
        with page.expect_download(timeout=12000) as saved:
            click(680, 22)
        assert saved.value.path().read_bytes() == project, 'stack undo changed the source project'
    print('Chromium: SER window, report CSV parity, source proof, manual Sigma and both byte-exact undos OK')


def verify_auto_count_display(page, binary):
    assert page.viewport_size == {'width': 1280, 'height': 800}
    page.reload()
    page.wait_for_selector('canvas[data-ready]', timeout=15000)

    def click(x, y):
        page.mouse.click(x, y)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')

    def protected():
        return page.evaluate("!window.dispatchEvent(new Event('beforeunload', {cancelable:true}))")

    # A flattened 65,536-sample stride of 15 shares a factor with this width,
    # so stride-only sampling misses the last fourteen columns. The narrow
    # portrait also leaves background on both sides: a non-background span is
    # not a reliable photo boundary.
    width, height = 495, 2001
    low, high = 1000.0, 2000.0
    fractions = (0.2, 0.4, 0.6, 0.8)
    expected = []
    for fraction in fractions:
        source_x = round(fraction * (width - 1))
        value = low + (high - low) * source_x / (width - 1)
        linear = (value - low) / (high - low)
        srgb = 12.92 * linear if linear <= 0.0031308 else 1.055 * linear ** (1 / 2.4) - 0.055
        expected.append(round(srgb * 255))

    # The launch photo is colored. Check it separately against the viewport
    # background, and require the monochrome probe to be empty before import.
    launch = """() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const y = 400;
        const row = ctx.getImageData(0, y, 960, 1).data;
        let left = -1, right = -1;
        for (let x = 0; x < 960; x++) {
            const i = 4*x;
            if (Math.max(Math.abs(row[i]-20), Math.abs(row[i+1]-22), Math.abs(row[i+2]-26)) > 8) {
                if (left < 0) left = x;
                right = x;
            }
        }
        if (right - left < 400) return {left, right, points: []};
        const points = [0.2,0.4,0.6,0.8].map(fraction => {
            const x = Math.round(left + (right - left) * fraction);
            return {x, y, rgba: Array.from(ctx.getImageData(x, y, 1, 1).data)};
        });
        return {left, right, points};
    }"""

    # One actual Canvas2D row supplies both the boundary and the samples. The
    # imported ramp is the only long opaque grayscale run; the colored launch
    # photo, viewport and inspector cannot satisfy this probe.
    probe = """() => {
        const ctx = document.querySelector('canvas').getContext('2d');
        const y = 400;
        const row = ctx.getImageData(0, y, 960, 1).data;
        let left = -1, right = -1, bestLeft = -1, bestRight = -1;
        for (let x = 0; x <= 960; x++) {
            const gray = x < 960 && row[4*x] === row[4*x+1] &&
                row[4*x+1] === row[4*x+2] && row[4*x+3] === 255;
            if (gray) {
                if (left < 0) left = x;
                right = x;
                if (right - left > bestRight - bestLeft) {
                    bestLeft = left;
                    bestRight = right;
                }
            } else {
                left = right = -1;
            }
        }
        if (bestRight - bestLeft < 100) return {left: bestLeft, right: bestRight, points: []};
        const points = [0.2,0.4,0.6,0.8].map(fraction => {
            const x = Math.round(bestLeft + (bestRight - bestLeft) * fraction);
            return {x, y, rgba: Array.from(ctx.getImageData(x, y, 1, 1).data)};
        });
        return {left: bestLeft, right: bestRight, points};
    }"""

    def wait_for_ramp(timeout=10000):
        page.wait_for_function("""expected => {
            const current = (PROBE)();
            return current.points.length === expected.length && current.points.every((point, i) =>
                point.rgba[3] === 255 && [0,1,2].every(channel =>
                    Math.abs(point.rgba[channel] - expected[i]) <= 2));
        }""".replace('PROBE', probe), arg=expected, timeout=timeout)

    before = page.evaluate(launch)
    assert len(before['points']) == 4 and not protected(), 'expected a clean launch page'
    assert all(max(point['rgba'][:3]) - min(point['rgba'][:3]) > 8 for point in before['points']), \
        'expected the colored launch photo, not the viewport background'
    assert page.evaluate(probe)['points'] == [], 'monochrome probe must be empty before import'
    with TemporaryDirectory(prefix='darkroom-counts-') as folder:
        source = Path(folder) / 'counts.fits'

        def card(keyword, value):
            return f'{keyword:<8}= {value:>20}'.encode('ascii').ljust(80, b' ')

        header = b''.join([
            card('SIMPLE', 'T'), card('BITPIX', '-32'), card('NAXIS', '2'),
            card('NAXIS1', width), card('NAXIS2', height), card('BSCALE', '1'),
            card('BZERO', '0'), b'END'.ljust(80, b' '),
        ])
        header = header.ljust((len(header) + 2879) // 2880 * 2880, b' ')
        row = struct.pack(f'>{width}f', *(low + (high - low) * x / (width - 1) for x in range(width)))
        pixels = row * height
        pixels = pixels.ljust((len(pixels) + 2879) // 2880 * 2880, b'\0')
        source.write_bytes(header + pixels)

        with page.expect_file_chooser(timeout=5000) as chosen:
            click(562, 24)  # Open
        chosen.value.set_files(source)
        page.wait_for_function("""before => {
            const current = (LAUNCH)();
            return current.points.length === before.points.length && current.points.some((point, i) =>
                point.rgba.some((value, channel) => value !== before.points[i].rgba[channel]));
        }""".replace('LAUNCH', launch), arg=before, timeout=15000)
        try:
            wait_for_ramp(timeout=6000)
        except TimeoutError as error:
            actual = page.evaluate(probe)
            coordinates = [(point['x'], point['y']) for point in actual['points']]
            raise AssertionError(
                f'automatic 0.1/99.9% count-range display missing: expected {expected} '
                f'at {coordinates}, got {actual}'
            ) from error
        automatic = page.evaluate(probe)
        assert not protected(), 'automatic display stretch marked the document dirty'

        click(88, 750)  # 关闭拉伸: ordinary clipped display
        page.wait_for_function("""() => {
            const current = (PROBE)();
            return current.points.length === 4 && current.points.every(point =>
                point.rgba[3] === 255 && point.rgba.slice(0, 3).every(value => value >= 254));
        }""".replace('PROBE', probe), timeout=10000)
        assert not protected(), 'linear display toggle marked the document dirty'
        click(88, 750)  # 屏显拉伸: restore the automatic display
        wait_for_ramp()
        restored = page.evaluate(probe)
        assert restored == automatic, 'display stretch round-trip changed the rendered ramp'
        assert not protected(), 'display stretch round-trip marked the document dirty'

        with page.expect_download(timeout=15000) as saved:
            click(680, 22)  # Save project
        project_bytes = saved.value.path().read_bytes()
        magic, version, project_width, project_height, active, layers = struct.unpack_from(
            '<8s5I', project_bytes
        )
        assert (magic, version, project_width, project_height, active, layers) == (
            b'DRKDOC01', 3, width, height, 0, 1
        )
        assert project_bytes[28] == 0, 'count fixture should have no selection'
        offset = 29
        name_length = struct.unpack_from('<I', project_bytes, offset)[0]
        offset += 4 + name_length + 7  # name, visibility, opacity, blend and clipping
        mask_flag, mask_enabled, mask_count = struct.unpack_from('<BBI', project_bytes, offset)
        offset += 6
        assert (mask_flag, mask_enabled, mask_count) == (0, 1, 0)
        offset += 80  # identity tone curves
        pixel_offset = offset
        assert len(project_bytes) == pixel_offset + width * height * 16
        sample_columns = (0, 99, 198, 297, 396, 494)
        expected_counts = [
            struct.unpack('<f', struct.pack('<f', low + (high - low) * x / (width - 1)))[0]
            for x in sample_columns
        ]
        for x, count in zip(sample_columns, expected_counts):
            pixel = struct.unpack_from('<4f', project_bytes, pixel_offset + ((height // 2) * width + x) * 16)
            assert pixel == (count, count, count, 1.0), (x, count, pixel)

        if binary is not None:
            project = Path(folder) / 'counts.darkroom'
            output = Path(folder) / 'counts-out.fits'
            project.write_bytes(project_bytes)
            subprocess.run(
                [str(binary.resolve()), 'convert', str(output), str(project)],
                check=True, timeout=45,
            )
            fits = output.read_bytes()
            values = {}
            for offset in range(0, len(fits) - 79, 80):
                card_text = fits[offset:offset + 80].decode('ascii')
                keyword = card_text[:8].strip()
                if keyword == 'END':
                    data_offset = (offset + 80 + 2879) // 2880 * 2880
                    break
                if card_text[8:10] == '= ':
                    values[keyword] = card_text[10:].split('/')[0].strip()
            else:
                raise AssertionError('missing FITS END card')
            assert values['SIMPLE'] == 'T' and values['BITPIX'] == '-32' and values['NAXIS'] == '2'
            assert values['NAXIS1'] == str(width) and values['NAXIS2'] == str(height)
            assert float(values['BSCALE']) == 1.0 and float(values['BZERO']) == 0.0
            for x, count in zip(sample_columns, expected_counts):
                sample = struct.unpack_from('>f', fits, data_offset + ((height // 2) * width + x) * 4)[0]
                assert sample == count, (x, count, sample)

    page.reload()
    page.wait_for_selector('canvas[data-ready]', timeout=15000)
    assert not protected(), 'clean page was not restored after the count-range check'
    print('Chromium: automatic 0.1/99.9% count-range FITS display, clipped toggle and lossless high-count project OK')


def verify_static_web_shell(repo_root):
    web_root = repo_root / 'web'
    index_path = web_root / 'index.html'
    manifest_path = web_root / 'manifest.json'
    assert index_path.is_file(), f'missing {index_path}'
    assert manifest_path.is_file(), f'missing {manifest_path}'
    manifest = json.loads(manifest_path.read_text(encoding='utf-8'))
    assert manifest.get('display') == 'standalone', manifest
    assert manifest.get('name') and manifest.get('short_name'), manifest
    html = index_path.read_text(encoding='utf-8')
    for marker in ('manifest.json', 'contextmenu', 'pointer_ex', 'key_event', 'paste_text', 'open_dropped_file', 'darkroomDownload'):
        assert marker in html, f'missing required Web shell hook: {marker}'
    scripts = re.findall(r'<script[^>]*>(.*?)</script>', html, flags=re.S)
    assert scripts, 'no inline script found in web/index.html'
    with TemporaryDirectory(prefix='darkroom-web-check-') as tmp:
        for idx, code in enumerate(scripts):
            js_file = Path(tmp) / f'inline_{idx}.mjs'
            js_file.write_text(code, encoding='utf-8')
            subprocess.run(['node', '--check', str(js_file)], check=True, timeout=15)
    print('Static Web/PWA smoke check OK: manifest.json, inline JS syntax, pointer/key/paste/drop/download hooks verified')


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, help='Also reopen the Web project and compare both exports using the native CLI')
root = Path(__file__).resolve().parent.parent
parser.add_argument('--web-dir', type=Path, default=root / 'dist/web',
                    help='Serve this unpacked Web bundle instead of dist/web')
parser.add_argument('--check-static', action='store_true',
                    help='Validate web/index.html, web/manifest.json, PWA hooks, and JS syntax headlessly')
args = parser.parse_args()
if args.check_static:
    verify_static_web_shell(root)
    sys.exit(0)
if sync_playwright is None:
    parser.error('playwright is required for full browser smoke runs (use --check-static for headless shell check)')
web_dir = args.web_dir.resolve()
for entry in ('index.html', 'euv_darkroom.js', 'euv_darkroom_bg.wasm', 'gif-worker.js'):
    if not (web_dir / entry).is_file():
        parser.error(f'missing Web bundle file: {web_dir / entry}')
httpd = ThreadingHTTPServer(('127.0.0.1', 0), partial(SimpleHTTPRequestHandler, directory=str(web_dir)))
threading.Thread(target=httpd.serve_forever, daemon=True).start()
try:
    with sync_playwright() as p:
        browser = p.chromium.launch(channel='chrome', headless=True)
        page = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        errors = []
        page.on('pageerror', lambda exc: errors.append(str(exc)))
        # Keep interception active between cancellation and the next click.
        choosers = []
        page.on('filechooser', lambda dialog: choosers.append(dialog))
        page.goto(f'http://127.0.0.1:{httpd.server_port}/')
        page.wait_for_selector('canvas[data-ready]', timeout=15000)
        def toolbar_visible(y, left, right, width):
            # The zoom and fit labels must stay visible to the right of the canvas row.
            return page.evaluate("""([y, left, right, width]) => {
                const ctx = document.querySelector('canvas').getContext('2d');
                const count = x => ctx.getImageData(x, y, width, 20).data
                    .reduce((n, v, i) => n + (i%4===1 && v>115 ? 1 : 0), 0);
                return count(left)>5 && count(right)>5;
            }""", [y, left, right, width])
        assert toolbar_visible(738, 8, 732, 145), 'desktop zoom controls clipped'
        initial = page.evaluate("document.querySelector('canvas').toDataURL()")
        assert len(initial)>50000, 'Expected photo on the first frame'
        gif = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        gif.on('pageerror', lambda exc: errors.append(str(exc)))
        # Install Chromium's file-chooser interception before the first toolbar action.
        gif_pickers = []
        gif.on('filechooser', lambda dialog: gif_pickers.append(dialog))
        try:
            gif.goto(page.url)
            gif.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_gif_worker(gif, args.binary)
            assert len(gif_pickers) == 1, len(gif_pickers)
        finally:
            gif.close()
        waves = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        waves.on('pageerror', lambda exc: errors.append(str(exc)))
        waves.on('filechooser', lambda dialog: None)
        try:
            waves.goto(page.url)
            waves.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_wavelet_luma(waves, args.binary)
        finally:
            waves.close()
        stamp = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        stamp.on('pageerror', lambda exc: errors.append(str(exc)))
        try:
            stamp.goto(f'http://127.0.0.1:{httpd.server_port}/')
            stamp.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_stamp(stamp, args.binary)
        finally:
            stamp.close()
        islands = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        islands.on('pageerror', lambda exc: errors.append(str(exc)))
        islands.on('filechooser', lambda dialog: None)
        try:
            islands.goto(page.url)
            islands.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_color_selection(islands, args.binary)
        finally:
            islands.close()
        ramps = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        ramps.on('pageerror', lambda exc: errors.append(str(exc)))
        try:
            ramps.goto(page.url)
            ramps.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_gradient(ramps, args.binary)
        finally:
            ramps.close()
        rgb = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        rgb.on('pageerror', lambda exc: errors.append(str(exc)))
        rgb.on('filechooser', lambda dialog: None)
        try:
            rgb.goto(page.url)
            rgb.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_rgb_alignment(rgb, args.binary)
        finally:
            rgb.close()
        stars = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        stars.on('pageerror', lambda exc: errors.append(str(exc)))
        # Arm interception before the first frame, as on the lunar import page.
        stars.on('filechooser', lambda dialog: None)
        try:
            stars.goto(page.url)
            stars.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_stars(stars, args.binary)
        finally:
            stars.close()
        # Keep the seven luminosity downloads in their own browser context. A
        # reload retains the existing download session and its outstanding files.
        tones = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        tones.on('pageerror', lambda exc: errors.append(str(exc)))
        try:
            tones.goto(page.url)
            tones.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_luminosity(tones, args.binary)
        finally:
            tones.close()
        gray = browser.new_page(viewport={'width': 1280, 'height': 800}, accept_downloads=True)
        gray.on('pageerror', lambda exc: errors.append(str(exc)))
        gray.on('filechooser', lambda dialog: None)
        try:
            gray.goto(page.url)
            gray.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_hot_pixel(gray, args.binary)
            gray.reload()
            gray.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_gray_card(gray)
            gray.reload()
            gray.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_meter_exposure(gray)
            gray.reload()
            gray.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_png_precision(gray, args.binary)
            gray.reload()
            gray.wait_for_selector('canvas[data-ready]', timeout=15000)
            verify_linear_range(gray, args.binary)
        finally:
            gray.close()
        page.bring_to_front()
        verify_auto_count_display(page, args.binary)
        choosers.clear()
        verify_layer_edits(page, args.binary)
        assert len(choosers) == 2, f'unexpected dirty picker count: {len(choosers)}'
        choosers.clear()
        page.reload()
        page.wait_for_selector('canvas[data-ready]', timeout=15000)
        verify_subject_stack(page, args.binary)
        assert len(choosers) == 1
        choosers.clear()
        page.reload()
        page.wait_for_selector('canvas[data-ready]', timeout=15000)
        verify_ser_window(page, args.binary)
        assert len(choosers) == 1
        choosers.clear()
        page.reload()
        page.wait_for_selector('canvas[data-ready]', timeout=15000)
        page.mouse.click(1100, 55)
        page.wait_for_timeout(450)
        assert page.evaluate("document.querySelector('canvas').toDataURL()")!=initial
        page.set_viewport_size({'width': 390, 'height': 844})
        page.wait_for_function("""() => {const c=document.querySelector('canvas'); return c.width===390 && c.height===844 && c.getContext('2d').getImageData(350,20,1,1).data[0]>160}""",timeout=8000)
        page.evaluate('() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))')
        assert page.evaluate("document.querySelector('canvas').width")==390
        assert toolbar_visible(401, 6, 288, 95), 'portrait zoom controls clipped'
        # The picker must stay reachable while the native dialog is pending.
        with page.expect_file_chooser(timeout=5000) as cancelled:
            page.mouse.click(30, 23)
        pending = cancelled.value.element
        assert pending.evaluate('e => e.isConnected && e.hidden'), 'pending file input detached'
        pending.dispatch_event('cancel')
        assert not pending.evaluate('e => e.isConnected'), 'cancelled picker was retained'
        assert page.locator('input[type=file]').count() == 0, 'cancel left a file input attached'

        # Reopen the same path after a successful import. Different pixels and
        # dimensions distinguish a fresh read from a stale preview or export.
        with TemporaryDirectory(prefix='darkroom-picker-') as folder:
            source = Path(folder) / 'test.png'
            previous = pending
            samples = [(32, 16, [22, 155, 91]), (48, 24, [196, 51, 32])]
            for count, (width, height, rgb) in enumerate(samples, start=2):
                source.write_bytes(solid_png(width, height, rgb))
                with page.expect_file_chooser(timeout=5000) as chosen:
                    page.mouse.click(30, 23)
                current = chosen.value.element
                assert current.evaluate('(e, old) => e !== old && e.isConnected && e.hidden', previous), \
                    'expected a fresh, attached hidden picker'
                assert page.locator('input[type=file]').count() == 1, 'expected exactly one pending picker'
                chosen.value.set_files(source)
                page.wait_for_function("""rgb => {
                    const ctx = document.querySelector('canvas').getContext('2d');
                    const p = ctx.getImageData(192, 180, 1, 1).data;
                    return rgb.every((value, i) => Math.abs(value - p[i]) <= 2);
                }""", arg=rgb, timeout=8000)
                assert not current.evaluate('e => e.isConnected'), 'completed picker was retained'
                assert page.locator('input[type=file]').count() == 0, 'unexpected file picker retained'
                with page.expect_download(timeout=6000) as saved:
                    page.mouse.click(354, 23)
                data = saved.value.path().read_bytes()
                assert data[16:25] == struct.pack('>IIB', width, height, 16), 'wrong dimensions or bit depth'
                assert len(choosers) == count, f'expected {count} chooser events, got {len(choosers)}'
                previous = current
        print('Chromium: same path reopened after successful import; fresh inputs and both PNG16 sizes OK')
        assert not errors, errors
        print('Chromium desktop, portrait, cancel/reopen, import and PNG16 export OK')
        browser.close()
finally:
    httpd.shutdown()
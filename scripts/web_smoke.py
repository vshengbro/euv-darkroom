"""Exercise the actual WebAssembly build in an installed Chromium browser."""
import argparse
import math
import struct
import subprocess
import threading
import zlib
from tempfile import TemporaryDirectory
from functools import partial
from http.server import ThreadingHTTPServer, SimpleHTTPRequestHandler
from pathlib import Path
from playwright.sync_api import TimeoutError, sync_playwright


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
    click(1082, 218)  # Curves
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
    print('Chromium: only the SER header and eight selected frames were read; project verified')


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


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, help='Also reopen the Web project and compare both exports using the native CLI')
root = Path(__file__).resolve().parent.parent
parser.add_argument('--web-dir', type=Path, default=root / 'dist/web',
                    help='Serve this unpacked Web bundle instead of dist/web')
args = parser.parse_args()
web_dir = args.web_dir.resolve()
for entry in ('index.html', 'euv_darkroom.js', 'euv_darkroom_bg.wasm'):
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
        page.bring_to_front()
        verify_auto_count_display(page, args.binary)
        choosers.clear()
        verify_layer_edits(page, args.binary)
        assert len(choosers) == 2, f'unexpected dirty picker count: {len(choosers)}'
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

        def chunk(name, data):
            return struct.pack('>I', len(data)) + name + data + struct.pack('>I', zlib.crc32(name + data))

        # Reopen the same path after a successful import. Different pixels and
        # dimensions distinguish a fresh read from a stale preview or export.
        with TemporaryDirectory(prefix='darkroom-picker-') as folder:
            source = Path(folder) / 'test.png'
            previous = pending
            samples = [(32, 16, [22, 155, 91]), (48, 24, [196, 51, 32])]
            for count, (width, height, rgb) in enumerate(samples, start=2):
                header = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)
                pixels = (b'\0' + bytes(rgb) * width) * height
                source.write_bytes(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', header)
                                   + chunk(b'IDAT', zlib.compress(pixels)) + chunk(b'IEND', b''))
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
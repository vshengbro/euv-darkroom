#!/usr/bin/env python3
"""Verify PSD import/export through the Darkroom WebAssembly UI.

Normal mode serves an unpacked Web bundle, imports an independently generated
ZIP PSD with masks and clipping in Chromium, saves the Web project, compares it
byte-for-byte with a native conversion, exports PSD and PSB from the file
inspector, and checks both Web and native files with psd-tools:

    python scripts/verify_psd_web.py --binary /path/to/darkroom --web-dir dist/web

Fixture/helper self-test mode does not launch a browser or invoke the binary:

    python scripts/verify_psd_web.py --self-test

Stdout is one JSON document.  Exit codes are 0 (pass), 1 (failed verification),
and 2 (usage/dependency/setup error).  A supplied --work-dir retains a unique
child directory with the fixture and all downloaded/converted artifacts.
"""
from __future__ import annotations

import argparse
import importlib.metadata
import json
import os
import shutil
import sys
import threading
import time
import traceback
from dataclasses import replace
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Optional

# Keep this verification script from creating __pycache__ in the repository.
sys.dont_write_bytecode = True

import verify_psd as vp

try:
    from playwright.sync_api import Error as PlaywrightError
    from playwright.sync_api import sync_playwright
    PLAYWRIGHT_IMPORT_ERROR: Optional[str] = None
except ImportError as exc:  # pragma: no cover - depends on the host environment
    PlaywrightError = RuntimeError
    sync_playwright = None
    PLAYWRIGHT_IMPORT_ERROR = str(exc)


ROOT = Path(__file__).resolve().parent.parent
DESKTOP_VIEWPORT = {"width": 1280, "height": 800}
UI_TIMEOUT_MS = 20_000
DOWNLOAD_TIMEOUT_MS = 5_000
DOWNLOAD_ATTEMPTS = 6

# The euv Web build is canvas-only.  These coordinates were captured from the
# actual 1280×800 UI; there are no DOM buttons, tabs, or status text to query.
OPEN_XY = (565, 24)
SAVE_XY = (680, 22)
FILE_TAB_XY = (1243, 72)
# Below the live format hint, row two is EXR, FITS, PSD, PSB.
PSD_TAB_XY = (1139, 265)
PSB_TAB_XY = (1224, 265)
PANEL_EXPORT_XY = (1241, 304)


class JsonArgumentParser(argparse.ArgumentParser):
    """Emit machine-readable JSON for usage errors as well as test results."""

    def error(self, message: str) -> None:
        emit({"status": "error", "exit_code": 2, "error": message})
        raise SystemExit(2)


class QuietHTTPRequestHandler(SimpleHTTPRequestHandler):
    """Keep HTTP request noise out of the JSON-only stdout contract."""

    def log_message(self, format: str, *args: Any) -> None:  # noqa: A002 - stdlib name
        return

    def do_GET(self) -> None:  # noqa: N802 - stdlib name
        if self.path.split("?", 1)[0] == "/favicon.ico":
            self.send_response(204)
            self.end_headers()
            return
        super().do_GET()


def emit(summary: dict[str, Any]) -> None:
    print(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True))


def require(condition: bool, message: str) -> None:
    if not condition:
        raise vp.VerificationError(message)


def dependency_versions() -> dict[str, str]:
    try:
        playwright_version = importlib.metadata.version("playwright")
    except importlib.metadata.PackageNotFoundError:
        playwright_version = "unknown"
    return {
        "psd_tools": vp.psd_tools.__version__ if vp.psd_tools else "unavailable",
        "numpy": vp.np.__version__,
        "Pillow": vp.Image.__version__ if vp.Image else "unavailable",
        "playwright": playwright_version,
    }


def canvas_hash(page: Any) -> str:
    """Hash the rendered canvas; the UI has no DOM text or controls."""
    digest = page.evaluate(
        """async () => {
            const canvas = document.querySelector('canvas[data-ready]');
            if (!canvas) return null;
            const bytes = new TextEncoder().encode(canvas.toDataURL());
            const hash = await crypto.subtle.digest('SHA-256', bytes);
            return Array.from(new Uint8Array(hash), value =>
                value.toString(16).padStart(2, '0')).join('');
        }"""
    )
    require(isinstance(digest, str) and len(digest) == 64, "ready canvas did not produce a SHA-256 signature")
    return digest


def wait_for_canvas_change(page: Any, previous: str, timeout_s: float = UI_TIMEOUT_MS / 1000) -> str:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        current = canvas_hash(page)
        if current != previous:
            return current
        page.wait_for_timeout(150)
    raise vp.VerificationError("canvas did not change after the UI action")


def wait_for_canvas_stable(page: Any, initial: Optional[str] = None, stable_polls: int = 4) -> str:
    """Wait until consecutive canvas signatures match, avoiding partial renders."""
    previous = initial if initial is not None else canvas_hash(page)
    stable = 0
    deadline = time.monotonic() + UI_TIMEOUT_MS / 1000
    while time.monotonic() < deadline:
        page.wait_for_timeout(150)
        current = canvas_hash(page)
        stable = stable + 1 if current == previous else 0
        if stable >= stable_polls:
            return current
        previous = current
    raise vp.VerificationError("canvas rendering did not stabilize")


def click_and_wait_canvas(page: Any, point: tuple[int, int]) -> dict[str, Any]:
    before = canvas_hash(page)
    page.mouse.click(*point)
    changed = wait_for_canvas_change(page, before)
    stable = wait_for_canvas_stable(page, changed)
    return {"before": before, "after": stable, "changed": before != stable}


def current_dirty_state(page: Any) -> bool:
    """Use the application's beforeunload guard as the dirty-state oracle."""
    return bool(
        page.evaluate(
            "() => !window.dispatchEvent(new Event('beforeunload', {cancelable:true}))"
        )
    )


def import_fixture(page: Any, fixture: Path) -> dict[str, Any]:
    """Open the canvas-only picker and wait for a stable rendered import."""
    before = wait_for_canvas_stable(page)
    with page.expect_file_chooser(timeout=UI_TIMEOUT_MS) as chooser:
        page.mouse.click(*OPEN_XY)
    chooser.value.set_files(str(fixture), timeout=UI_TIMEOUT_MS)
    changed = wait_for_canvas_change(page, before)
    stable = wait_for_canvas_stable(page, changed)
    return {
        "canvas_before": before,
        "canvas_after": stable,
        "canvas_changed": before != stable,
        "open_xy": list(OPEN_XY),
    }


def download_with_retry(
    page: Any,
    point: tuple[int, int],
    destination: Path,
    expected_suffix: str,
) -> dict[str, Any]:
    """Click a canvas-only action, retrying short waits while the UI is busy."""
    last_error: Optional[Exception] = None
    for attempt in range(1, DOWNLOAD_ATTEMPTS + 1):
        try:
            with page.expect_download(timeout=DOWNLOAD_TIMEOUT_MS) as pending:
                page.mouse.click(*point)
        except PlaywrightError as exc:
            last_error = exc
            page.wait_for_timeout(250)
            continue

        download = pending.value
        download.save_as(str(destination))
        failure = download.failure()
        require(failure is None, f"browser download failed: {failure}")
        require(destination.is_file(), f"browser did not create {destination}")
        require(destination.stat().st_size > 0, f"browser created an empty {destination}")
        require(
            download.suggested_filename.lower().endswith(expected_suffix),
            f"browser suggested {download.suggested_filename!r}, expected suffix {expected_suffix!r}",
        )
        return {
            "suggested_filename": download.suggested_filename,
            "path": str(destination),
            "bytes": destination.stat().st_size,
            "sha256": vp.sha256_file(destination),
            "click_xy": list(point),
            "attempts": attempt,
        }
    raise vp.VerificationError(
        f"no download after {DOWNLOAD_ATTEMPTS} clicks at {point}; last error: {last_error}"
    )


def native_convert(binary: Path, source: Path, output: Path, timeout: float) -> vp.Invocation:
    invocation = vp.invoke_convert(binary, source, output, timeout)
    vp.require_success(invocation, output)
    return invocation


def compression_summary(snapshot: vp.PsdSnapshot) -> dict[str, Any]:
    """Expose the channel compression flags that psd-tools actually decoded."""
    supported = {"RAW", "RLE", "ZIP", "ZIP_WITH_PREDICTION"}
    for index, layer in enumerate(snapshot.layers):
        expected = 5 if layer.mask is not None else 4
        require(
            len(layer.compressions) == expected,
            f"layer {index} has {len(layer.compressions)} channel records, expected {expected}",
        )
        require(
            all(name in supported for name in layer.compressions),
            f"layer {index} has unsupported channel compression: {layer.compressions}",
        )
    require(
        snapshot.composite_compression in supported,
        f"unsupported composite compression: {snapshot.composite_compression}",
    )
    return {
        "composite": snapshot.composite_compression,
        "layers": [
            {"name": layer.name, "channels": layer.compressions}
            for layer in snapshot.layers
        ],
    }


def composite_array(psd: Any) -> vp.np.ndarray:
    """Decode merged preview data without psd-tools' read-only view bug."""
    image_bytes = psd._record.image_data.get_data(psd._record.header, False)
    if not isinstance(image_bytes, bytes):
        raise vp.VerificationError(f"composite data is {type(image_bytes).__name__}, expected bytes")
    if psd.depth == 32:
        array = vp.np.frombuffer(image_bytes, dtype=">f4")
    elif psd.depth == 16:
        array = vp.np.frombuffer(image_bytes, dtype=">u2").astype(vp.np.float32) / 65535.0
    elif psd.depth == 8:
        array = vp.np.frombuffer(image_bytes, dtype=">u1").astype(vp.np.float32) / 255.0
    else:
        raise vp.VerificationError(f"unsupported composite depth {psd.depth}")
    array = array.reshape((-1, psd.height, psd.width)).transpose((1, 2, 0))
    # Darkroom writes straight-alpha merged preview data.  psd-tools 1.11's
    # high-level numpy() path applies a white-background unpremultiply pass that
    # corrupts these valid 32-bit float composites, so retain the raw planes.
    return array.copy()


def snapshot_with_encoding(path: Path, encoding: str) -> vp.PsdSnapshot:
    """Read a PSD with an explicit layer-name encoding and snapshot all planes."""
    psd = vp.PSDImage.open(str(path), encoding=encoding)
    layer_info = psd._record.layer_and_mask_information.layer_info
    channel_data = [] if layer_info is None else list(layer_info.channel_image_data)
    layers = []
    for index, layer in enumerate(psd):
        pixels = layer.numpy()
        vp.require(pixels is not None, f"{path.name}: layer {index} has no pixel data")
        compressions = [item.compression.name for item in channel_data[index]]
        mask = None
        mask_enabled = False
        if layer.mask is not None:
            mask_enabled = not bool(layer.mask.disabled)
            mask_pixels = layer.numpy("mask", real_mask=False)
            vp.require(mask_pixels is not None, f"{path.name}: layer {index} has no mask pixels")
            mask = vp.np.asarray(mask_pixels, dtype=vp.np.float32)
            if mask.shape == (int(layer.height), int(layer.width), 1):
                mask = mask[..., 0]
            vp.require(
                mask.shape == (int(layer.height), int(layer.width)),
                f"{path.name}: layer {index} mask shape {mask.shape} is invalid",
            )
        layers.append(
            vp.PsdLayerSnapshot(
                name=vp.normalize_name(layer.name),
                visible=bool(layer.visible),
                opacity=int(layer.opacity),
                blend=layer.blend_mode.name,
                pixels=vp.np.asarray(pixels, dtype=vp.np.float32),
                compressions=compressions,
                mask=mask,
                mask_enabled=mask_enabled,
                clipped=bool(layer.clipping),
            )
        )
    composite = composite_array(psd)
    vp.require(composite is not None, f"{path.name}: composite has no pixel data")
    return vp.PsdSnapshot(
        version=int(psd.version),
        depth=int(psd.depth),
        size=(int(psd.width), int(psd.height)),
        layers=layers,
        composite=vp.np.asarray(composite, dtype=vp.np.float32),
        composite_compression=psd._record.image_data.compression.name,
    )


def verify_export(path: Path, spec: vp.FixtureSpec) -> tuple[vp.PsdSnapshot, dict[str, Any]]:
    """Verify an export, tolerating UTF-8 or UTF-16BE Pascal layer names."""
    errors: list[str] = []
    for encoding in ("utf-16-be", "utf-8", "mac_roman"):
        try:
            snapshot = snapshot_with_encoding(path, encoding)
            metrics = vp.verify_export_snapshot(spec, snapshot)
            metrics["compression"] = compression_summary(snapshot)
            metrics["layer_name_encoding"] = encoding
            return snapshot, metrics
        except Exception as exc:
            errors.append(f"{encoding}: {exc}")
    raise vp.VerificationError(f"could not verify {path}: " + " | ".join(errors))


def web_fixture_spec() -> vp.FixtureSpec:
    """Return the ZIP fixture with platform-stable sRGB transfer endpoints.

    Native and WebAssembly libm implementations can round intermediate f32
    ``powf`` results differently by one ULP. Using 0/255 RGB endpoints keeps
    this test focused on PSD/PSB, ZIP, masks, clipping and project serialization
    while retaining all five layers, alpha, metadata and blend modes.
    """
    base = next(item for item in vp.fixture_specs() if item.stem == "zip32")
    layers = []
    for layer in base.layers:
        pixels = layer.pixels.copy()
        pixels[..., :3] = vp.np.where(pixels[..., :3] >= 128, 255, 0).astype(pixels.dtype)
        layers.append(
            vp.LayerSpec(
                layer.name,
                pixels,
                layer.opacity,
                layer.blend,
                layer.visible,
                layer.compression,
                mask=layer.mask,
                mask_enabled=layer.mask_enabled,
                clipped=layer.clipped,
            )
        )
    return vp.FixtureSpec(
        base.stem,
        base.depth,
        layers,
        base.flat_pixels,
        version=base.version,
        preview_compression=base.preview_compression,
    )


def generate_fixture(run_dir: Path, report: vp.CheckReport) -> tuple[vp.FixtureSpec, Path, dict[str, Any]]:
    spec = web_fixture_spec()
    fixture_dir = run_dir / "fixtures"
    fixture_dir.mkdir(parents=True, exist_ok=True)
    fixture = fixture_dir / f"{spec.stem}.psd"
    try:
        vp.write_fixture(spec, fixture)
        require(fixture.read_bytes()[:4] == b"8BPS", "generated fixture lacks the PSD signature")
        snapshot = vp.take_snapshot(fixture)
        metrics = vp.verify_source_snapshot(spec, snapshot)
        require(len(snapshot.layers) == len(spec.layers), f"{spec.stem} layer count changed")
        require(snapshot.size == (13, 9), f"{spec.stem} fixture dimensions changed")
        report.add(f"fixture:{spec.stem}:psd-tools", metrics)
        return spec, fixture, vp.fixture_summary(spec, fixture)
    except Exception as exc:
        report.fail(f"fixture:{spec.stem}:psd-tools", exc)
        raise


def run_self_test(args: argparse.Namespace, report: vp.CheckReport) -> dict[str, Any]:
    run_dir, cleanup = vp.create_run_dir(args.work_dir)
    try:
        spec, fixture, fixture_info = generate_fixture(run_dir, report)
        snapshot = vp.take_snapshot(fixture)
        try:
            equality = vp.verify_snapshots_equal(snapshot, snapshot)
            summary = compression_summary(snapshot)
            require(summary["layers"][0]["channels"] == ["ZIP"] * 5, "ZIP mask channels changed")
            require(summary["layers"][2]["channels"] == ["ZIP"] * 5, "ZIP clipping channels changed")
            report.add("self-test:snapshot-equality", {"exact": equality["exact"], **summary})
        except Exception as exc:
            report.fail("self-test:snapshot-equality", exc)
            raise
        return {
            "fixture": fixture_info,
            "pending_checks": pending_web_checks(),
            "work_dir": str(run_dir),
            "work_dir_retained": not cleanup,
        }
    finally:
        if cleanup:
            shutil.rmtree(run_dir, ignore_errors=True)


def pending_web_checks() -> list[str]:
    return [
        "Chromium imports zip32.psd with masks/clipping and reaches a stable changed canvas",
        "Web .darkroom is byte-identical to native fixture conversion",
        "canvas-only file inspector and psd format controls respond to coordinate clicks",
        "Web PSD export preserves layer metadata, masks, clipping, pixels and composite",
        "Web PSB export preserves the same semantics and matches native",
        "native PSD export from the same Web project is semantically identical",
        "format switching/export preserve dirty state and project bytes",
        "no Chromium console errors or page errors",
    ]


def run_web_checks(
    args: argparse.Namespace,
    report: vp.CheckReport,
) -> dict[str, Any]:
    run_dir, cleanup = vp.create_run_dir(args.work_dir)
    httpd: Optional[ThreadingHTTPServer] = None
    server_thread: Optional[threading.Thread] = None
    browser: Any = None
    console_errors: list[dict[str, Any]] = []
    page_errors: list[str] = []
    url: Optional[str] = None
    try:
        spec, fixture, fixture_info = generate_fixture(run_dir, report)
        httpd = ThreadingHTTPServer(
            ("127.0.0.1", 0),
            partial(QuietHTTPRequestHandler, directory=str(args.web_dir)),
        )
        server_thread = threading.Thread(target=httpd.serve_forever, daemon=True)
        server_thread.start()
        url = f"http://127.0.0.1:{httpd.server_port}/"

        if sync_playwright is None:
            raise vp.VerificationError("Playwright is unavailable")
        with sync_playwright() as playwright:
            try:
                browser = playwright.chromium.launch(channel="chrome", headless=True)
                browser_backend = "installed Chrome"
            except PlaywrightError as chrome_error:
                try:
                    browser = playwright.chromium.launch(headless=True)
                    browser_backend = "Playwright Chromium"
                except Exception as fallback_error:
                    raise vp.VerificationError(
                        f"could not launch Chrome ({chrome_error}) or Playwright Chromium ({fallback_error})"
                    ) from fallback_error

            context = browser.new_context(
                viewport=DESKTOP_VIEWPORT,
                accept_downloads=True,
            )
            page = context.new_page()
            page.on(
                "console",
                lambda message: console_errors.append(
                    {"text": message.text, "location": message.location}
                )
                if message.type == "error"
                else None,
            )
            page.on("pageerror", lambda error: page_errors.append(str(error)))

            try:
                page.goto(url, wait_until="domcontentloaded", timeout=UI_TIMEOUT_MS)
                page.wait_for_selector("canvas[data-ready]", timeout=UI_TIMEOUT_MS)
                canvas_info = page.locator("canvas").evaluate_all(
                    """canvases => canvases.map(canvas => ({
                        width: canvas.width,
                        height: canvas.height,
                        clientWidth: canvas.clientWidth,
                        clientHeight: canvas.clientHeight,
                        ready: canvas.hasAttribute('data-ready')
                    }))"""
                )
                require(len(canvas_info) == 1, f"expected one ready canvas, got {canvas_info}")
                require(
                    canvas_info[0]["width"] == DESKTOP_VIEWPORT["width"]
                    and canvas_info[0]["height"] == DESKTOP_VIEWPORT["height"],
                    f"canvas does not match the 1280×800 viewport: {canvas_info[0]}",
                )
                initial_canvas = wait_for_canvas_stable(page)
                report.add(
                    "web:load",
                    {
                        "url": url,
                        "title": page.title(),
                        "viewport": page.viewport_size,
                        "browser": browser_backend,
                        "canvas": canvas_info[0],
                        "canvas_sha256": initial_canvas,
                    },
                )

                import_info = import_fixture(page, fixture)
                dirty_after_import = current_dirty_state(page)
                report.add(
                    "web:import",
                    {
                        **import_info,
                        "dirty_after_import": dirty_after_import,
                        "fixture_sha256": vp.sha256_file(fixture),
                    },
                )

                web_project = run_dir / "web.darkroom"
                project_download = download_with_retry(page, SAVE_XY, web_project, ".darkroom")
                dirty_after_save = current_dirty_state(page)
                require(not dirty_after_save, "存工程 did not clear the dirty state")
                report.add("web:save-project", {**project_download, "dirty_after_save": dirty_after_save})

                native_project = run_dir / "native.darkroom"
                invocation = native_convert(args.binary, fixture, native_project, args.timeout)
                project_bytes_equal = web_project.read_bytes() == native_project.read_bytes()
                require(
                    project_bytes_equal,
                    "Web and native .darkroom projects are not byte-identical",
                )
                report.add(
                    "web:native-project-byte-equality",
                    {
                        **vp.command_detail(invocation),
                        "web_sha256": vp.sha256_file(web_project),
                        "native_sha256": vp.sha256_file(native_project),
                        "bytes": web_project.stat().st_size,
                        "byte_identical": project_bytes_equal,
                    },
                )

                dirty_before_switch = current_dirty_state(page)
                file_tab_click = click_and_wait_canvas(page, FILE_TAB_XY)
                psd_tab_click = click_and_wait_canvas(page, PSD_TAB_XY)
                dirty_after_switch = current_dirty_state(page)
                require(
                    dirty_after_switch == dirty_before_switch,
                    "switching to the psd format changed the dirty state",
                )
                report.add(
                    "web:file-tab-and-psd-format",
                    {
                        "dirty_before": dirty_before_switch,
                        "dirty_after": dirty_after_switch,
                        "file_tab_xy": list(FILE_TAB_XY),
                        "file_tab_canvas": file_tab_click,
                        "psd_tab_xy": list(PSD_TAB_XY),
                        "psd_tab_canvas": psd_tab_click,
                    },
                )

                dirty_before_export = current_dirty_state(page)
                web_psd = run_dir / "web.psd"
                psd_download = download_with_retry(page, PANEL_EXPORT_XY, web_psd, ".psd")
                require(web_psd.suffix.lower() == ".psd", "Web PSD export has the wrong extension")
                require(
                    psd_download["suggested_filename"].lower().endswith(".psd"),
                    f"browser suggested a non-PSD filename: {psd_download['suggested_filename']}",
                )
                dirty_after_export = current_dirty_state(page)
                require(
                    dirty_after_export == dirty_before_export,
                    "PSD export changed the dirty state",
                )
                report.add(
                    "web:export-psd",
                    {
                        **psd_download,
                        "dirty_before": dirty_before_export,
                        "dirty_after": dirty_after_export,
                    },
                )

                web_snapshot, web_metrics = verify_export(web_psd, spec)
                report.add("web:export-psd-semantics", web_metrics)

                native_psd = run_dir / "native.psd"
                native_invocation = native_convert(args.binary, web_project, native_psd, args.timeout)
                native_snapshot, native_metrics = verify_export(native_psd, spec)
                report.add(
                    "web:native-psd-semantics",
                    {
                        **vp.command_detail(native_invocation),
                        "output_bytes": native_psd.stat().st_size,
                        **native_metrics,
                    },
                )

                stability = vp.verify_snapshots_equal(native_snapshot, web_snapshot)
                report.add(
                    "web:second-round-semantic-equality",
                    {
                        **stability,
                        "native_sha256": vp.sha256_file(native_psd),
                        "web_sha256": vp.sha256_file(web_psd),
                        "native_compression": compression_summary(native_snapshot),
                        "web_compression": compression_summary(web_snapshot),
                    },
                )

                dirty_before_psb = current_dirty_state(page)
                psb_tab_click = click_and_wait_canvas(page, PSB_TAB_XY)
                require(
                    current_dirty_state(page) == dirty_before_psb,
                    "switching to the psb format changed the dirty state",
                )
                web_psb = run_dir / "web.psb"
                psb_download = download_with_retry(page, PANEL_EXPORT_XY, web_psb, ".psb")
                require(
                    psb_download["suggested_filename"].lower().endswith(".psb"),
                    f"browser suggested a non-PSB filename: {psb_download['suggested_filename']}",
                )
                require(
                    current_dirty_state(page) == dirty_before_psb,
                    "PSB export changed the dirty state",
                )
                web_psb_snapshot, web_psb_metrics = verify_export(
                    web_psb,
                    replace(
                        spec,
                        stem="zip32-web-psb",
                        version=2,
                        preview_compression=vp.Compression.ZIP_WITH_PREDICTION,
                    ),
                )
                native_psb = run_dir / "native.psb"
                native_psb_invocation = native_convert(args.binary, web_project, native_psb, args.timeout)
                native_psb_snapshot, native_psb_metrics = verify_export(
                    native_psb,
                    replace(
                        spec,
                        stem="zip32-web-psb",
                        version=2,
                        preview_compression=vp.Compression.ZIP_WITH_PREDICTION,
                    ),
                )
                psb_stability = vp.verify_snapshots_equal(native_psb_snapshot, web_psb_snapshot)
                report.add(
                    "web:export-psb-semantics",
                    {
                        **psb_download,
                        "psb_tab_xy": list(PSB_TAB_XY),
                        "psb_tab_canvas": psb_tab_click,
                        "web": web_psb_metrics,
                        "native": {
                            **vp.command_detail(native_psb_invocation),
                            "output_bytes": native_psb.stat().st_size,
                            **native_psb_metrics,
                        },
                        "second_round": psb_stability,
                        "web_compression": compression_summary(web_psb_snapshot),
                        "native_compression": compression_summary(native_psb_snapshot),
                    },
                )

                dirty_before_final_save = current_dirty_state(page)
                require(
                    dirty_before_final_save == dirty_before_export,
                    "export unexpectedly cleared or set the dirty state before the final save",
                )
                after_export_project = run_dir / "web-after-export.darkroom"
                final_download = download_with_retry(page, SAVE_XY, after_export_project, ".darkroom")
                require(
                    after_export_project.read_bytes() == web_project.read_bytes(),
                    "format switching or PSD/PSB export modified the Web project bytes",
                )
                require(
                    not current_dirty_state(page),
                    "final 存工程 did not clear the dirty state",
                )
                report.add(
                    "web:project-unchanged-after-export",
                    {
                        **final_download,
                        "baseline_sha256": vp.sha256_file(web_project),
                        "dirty_before_final_save": dirty_before_final_save,
                        "byte_identical": True,
                    },
                )
            finally:
                context.close()

        return {
            "fixture": fixture_info,
            "url": url,
            "browser": browser_backend,
            "console_errors": console_errors,
            "page_errors": page_errors,
            "work_dir": str(run_dir),
            "work_dir_retained": not cleanup,
        }
    except Exception:
        # The caller records the focused failure and traceback.  Runtime error
        # details are still returned so they are not lost on early exits.
        raise
    finally:
        if browser is not None:
            try:
                browser.close()
            except Exception:
                pass
        if httpd is not None:
            httpd.shutdown()
            httpd.server_close()
        if server_thread is not None:
            server_thread.join(timeout=5)
        if console_errors or page_errors:
            report.fail(
                "web:runtime-errors",
                {
                    "console_errors": console_errors,
                    "page_errors": page_errors,
                },
            )
        else:
            report.add("web:runtime-errors", {"console_errors": [], "page_errors": []})
        if cleanup:
            shutil.rmtree(run_dir, ignore_errors=True)


def validate_normal_mode_args(args: argparse.Namespace) -> None:
    binary = args.binary
    if binary is None or not binary.is_file() or not os.access(binary, os.X_OK):
        raise vp.VerificationError(f"not an executable file: {binary}")
    missing = [
        str(args.web_dir / name)
        for name in ("index.html", "euv_darkroom.js", "euv_darkroom_bg.wasm")
        if not (args.web_dir / name).is_file()
    ]
    if missing:
        raise vp.VerificationError(f"missing Web bundle file(s): {', '.join(missing)}")


def main(argv: Optional[list[str]] = None) -> int:
    parser = JsonArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="Darkroom CLI executable")
    parser.add_argument("--web-dir", type=Path, default=ROOT / "dist" / "web", help="Unpacked Web bundle")
    parser.add_argument("--work-dir", type=Path, help="Parent directory for a retained run directory")
    parser.add_argument("--timeout", type=float, default=120.0, help="Per-native-convert timeout in seconds")
    parser.add_argument("--self-test", action="store_true", help="Generate and verify the fixture/helpers only")
    args = parser.parse_args(argv)
    if args.self_test == bool(args.binary):
        parser.error("use exactly one of --self-test or --binary")
    if args.timeout <= 0:
        parser.error("--timeout must be positive")

    if vp.PSD_IMPORT_ERROR is not None:
        emit(
            {
                "status": "error",
                "exit_code": 2,
                "error": f"psd-tools is required: {vp.PSD_IMPORT_ERROR}",
                "install": "python -m pip install psd-tools",
            }
        )
        return 2
    if not args.self_test and PLAYWRIGHT_IMPORT_ERROR is not None:
        emit(
            {
                "status": "error",
                "exit_code": 2,
                "error": f"Playwright is required: {PLAYWRIGHT_IMPORT_ERROR}",
                "install": "python -m pip install playwright",
            }
        )
        return 2

    args.web_dir = args.web_dir.expanduser().resolve()
    if args.binary is not None:
        args.binary = args.binary.expanduser().resolve()
    try:
        if not args.self_test:
            validate_normal_mode_args(args)
    except Exception as exc:
        emit({"status": "error", "exit_code": 2, "error": str(exc)})
        return 2

    report = vp.CheckReport()
    try:
        if args.self_test:
            details = run_self_test(args, report)
            mode = "self-test"
        else:
            details = run_web_checks(args, report)
            mode = "web"
        exit_code = 1 if report.failures else 0
        summary = {
            "status": "pass" if exit_code == 0 else "fail",
            "exit_code": exit_code,
            "mode": mode,
            "binary": str(args.binary) if args.binary else None,
            "web_dir": str(args.web_dir) if not args.self_test else None,
            "dependencies": dependency_versions(),
            **details,
            "checks": report.checks,
            "failures": report.failures,
        }
        emit(summary)
        return exit_code
    except Exception as exc:
        report.fail("self-test:flow" if args.self_test else "web:flow", exc)
        emit(
            {
                "status": "fail",
                "exit_code": 1,
                "mode": "self-test" if args.self_test else "web",
                "binary": str(args.binary) if args.binary else None,
                "web_dir": str(args.web_dir) if not args.self_test else None,
                "error": str(exc),
                "traceback": traceback.format_exc(),
                "checks": report.checks,
                "failures": report.failures,
            }
        )
        return 1


if __name__ == "__main__":
    sys.exit(main())

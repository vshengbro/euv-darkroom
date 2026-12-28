#!/usr/bin/env python3
"""Independent PSD interoperability checks for Darkroom.

Fixture generation and all PSD reads use psd-tools, not Darkroom's codec.  The
full mode exercises the public CLI only:

    BINARY convert OUT.darkroom IN.psd
    BINARY convert OUT.psd IN.darkroom
    BINARY convert OUT.psb IN.psb
    BINARY convert OUT.psd IN.psd

Fixture-only mode is useful before PSD support is available in the binary:

    python scripts/verify_psd.py --self-test

The default temporary directory follows TMPDIR and is removed.  When
--work-dir is supplied, a unique child directory is created and retained for
inspection.  Stdout is one JSON document; exit codes are 0 (pass), 1 (failed
verification), and 2 (usage/dependency/setup error).
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import traceback
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Any, Optional

import numpy as np

try:
    import psd_tools
    from PIL import Image
    from psd_tools import PSDImage
    from psd_tools.constants import BlendMode, ChannelID, Clipping, Compression
    from psd_tools.psd.layer_and_mask import (
        ChannelData,
        ChannelDataList,
        ChannelInfo,
        MaskData,
        MaskFlags,
        compress,
    )
    PSD_IMPORT_ERROR: Optional[str] = None
except ImportError as exc:  # pragma: no cover - exercised only without psd-tools
    PSD_IMPORT_ERROR = str(exc)
    psd_tools = None
    Image = None
    PSDImage = None
    BlendMode = None
    ChannelID = None
    Clipping = None
    Compression = None
    ChannelData = None
    ChannelDataList = None
    ChannelInfo = None
    MaskData = None
    MaskFlags = None
    compress = None


WIDTH = 13
HEIGHT = 9
JSON_ENCODING = "utf-8"


class VerificationError(RuntimeError):
    """A behavioral contract was not met."""


def require(condition: bool, message: str) -> None:
    if not condition:
        raise VerificationError(message)


@dataclass
class LayerSpec:
    name: str
    pixels: np.ndarray
    opacity: int
    blend: Any
    visible: bool
    compression: Any
    mask: Optional[np.ndarray] = None
    mask_enabled: bool = True
    clipped: bool = False


@dataclass
class FixtureSpec:
    stem: str
    depth: int
    layers: list[LayerSpec]
    flat_pixels: Optional[np.ndarray] = None
    version: int = 1
    preview_compression: Optional[Any] = None

    @property
    def size(self) -> tuple[int, int]:
        pixels = self.flat_pixels if self.flat_pixels is not None else self.layers[0].pixels
        return int(pixels.shape[1]), int(pixels.shape[0])


@dataclass
class PsdLayerSnapshot:
    name: str
    visible: bool
    opacity: int
    blend: str
    pixels: np.ndarray
    compressions: list[str]
    mask: Optional[np.ndarray]
    mask_enabled: bool
    clipped: bool


@dataclass
class PsdSnapshot:
    version: int
    depth: int
    size: tuple[int, int]
    layers: list[PsdLayerSnapshot]
    composite: np.ndarray
    composite_compression: str


@dataclass
class Invocation:
    returncode: int
    stdout: str
    stderr: str
    timed_out: bool
    input_hash_before: str
    input_hash_after: str
    output_hash_before: Optional[str]
    output_hash_after: Optional[str]
    output_existed_before: bool
    output_exists_after: bool


class CheckReport:
    def __init__(self) -> None:
        self.checks: list[dict[str, Any]] = []

    def add(self, name: str, detail: Optional[dict[str, Any]] = None) -> None:
        entry: dict[str, Any] = {"name": name, "status": "pass"}
        if detail:
            entry["detail"] = detail
        self.checks.append(entry)

    def fail(self, name: str, error: Any) -> None:
        self.checks.append({"name": name, "status": "fail", "error": str(error)})

    @property
    def failures(self) -> int:
        return sum(check["status"] == "fail" for check in self.checks)


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


def pattern(depth: int, variant: int) -> np.ndarray:
    """Return deterministic HxWx4 encoded pixels with awkward alpha values."""
    y, x = np.indices((HEIGHT, WIDTH), dtype=np.int64)
    if depth == 8:
        red = (x * 19 + y * 7 + variant * 31) % 256
        green = (x * 3 + y * 29 + variant * 47 + 11) % 256
        blue = (x * 41 + y * 5 + variant * 13 + 23) % 256
        alpha = (x * 29 + y * 17 + variant * 53) % 256
        alpha[0, 0] = 0
        alpha[0, 1] = 255
        alpha[1, 0] = 73
        alpha[-1, -1] = 255
        return np.stack((red, green, blue, alpha), axis=-1).astype(np.uint8)
    if depth == 16:
        red = (x * 4729 + y * 1013 + variant * 7919 + 1) % 65536
        green = (x * 1877 + y * 3253 + variant * 6113 + 17) % 65536
        blue = (x * 6287 + y * 769 + variant * 3571 + 29) % 65536
        alpha = (x * 12007 + y * 5003 + variant * 997) % 65536
        alpha[0, 0] = 0
        alpha[0, 1] = 65535
        alpha[1, 0] = 21845
        alpha[-1, -1] = 65535
        return np.stack((red, green, blue, alpha), axis=-1).astype(np.uint16)
    if depth == 32:
        red = -1.25 + x * 0.37 + y * 0.11 + variant * 0.23
        green = 0.001 + x * 0.23 - y * 0.07 + variant * 0.11
        blue = 2.5 - x * 0.19 + y * 0.13 - variant * 0.17
        alpha = ((x * 37 + y * 19 + variant * 11) % 101).astype(np.float32) / 100.0
        alpha[0, 0] = 0.0
        alpha[0, 1] = 1.0
        alpha[1, 0] = 0.375
        alpha[-1, -1] = 1.0
        pixels = np.stack((red, green, blue, alpha), axis=-1).astype(np.float32)
        pixels[0, 2, 0] = -0.0
        return pixels
    raise ValueError(f"unsupported fixture depth {depth}")


def mask_pattern(variant: int) -> np.ndarray:
    """Return a deterministic HxW float32 layer mask with hard and soft values."""
    y, x = np.indices((HEIGHT, WIDTH), dtype=np.int64)
    mask = ((x * 37 + y * 53 + variant * 29) % 1009).astype(np.float32) / np.float32(1008.0)
    mask[0, 0] = 0.0
    mask[0, 1] = 1.0
    mask[1, 0] = 0.375
    mask[-1, -1] = 0.625
    return mask


def fixture_specs() -> list[FixtureSpec]:
    layered8 = [
        LayerSpec("背景 · 夜色 🌙", pattern(8, 0), 255, BlendMode.NORMAL, True, Compression.RAW),
        LayerSpec("RAW 纹理 / 01", pattern(8, 1), 173, BlendMode.MULTIPLY, True, Compression.RAW),
        LayerSpec("RLE 高光 · 半透明", pattern(8, 2), 91, BlendMode.SCREEN, True, Compression.RLE),
        LayerSpec("隐藏层 · Hidden 99", pattern(8, 3), 137, BlendMode.DIFFERENCE, False, Compression.RLE),
    ]
    layered16 = [
        LayerSpec("十六位底色", pattern(16, 0), 255, BlendMode.NORMAL, True, Compression.RAW),
        LayerSpec("RAW · 半透明 16", pattern(16, 1), 201, BlendMode.OVERLAY, True, Compression.RLE),
        LayerSpec("隐藏 · RLE 16", pattern(16, 2), 255, BlendMode.COLOR_DODGE, False, Compression.RAW),
    ]
    hdr_layers = [
        LayerSpec("HDR 负值 · Linear", pattern(32, 0), 255, BlendMode.NORMAL, True, Compression.RAW),
        LayerSpec("HDR > 1 · RLE", pattern(32, 1), 211, BlendMode.SCREEN, True, Compression.RLE),
        LayerSpec("隐藏 HDR · 透明 RGB", pattern(32, 2), 255, BlendMode.DIFFERENCE, False, Compression.RAW),
    ]
    hidden = hdr_layers[-1].pixels
    hidden[0, 0] = (-0.0, 8.5, -2.25, 0.0)
    hidden[0, 1] = (-3.5, 1.75, 12.0, 0.0)
    hidden[1, 0] = (4.25, -0.0, -6.5, 0.0)
    flat = pattern(16, 5)[..., :3].copy()
    zip_hidden = pattern(32, 4)
    zip_hidden[0, 0] = (-0.0, 8.5, -2.25, 0.0)
    zip_hidden[0, 1] = (-3.5, 1.75, 12.0, 0.0)
    zip_hidden[1, 0] = (4.25, -0.0, -6.5, 0.0)
    zip_layers = [
        LayerSpec(
            "ZIP 底色 · 夜 🌙",
            pattern(32, 0),
            255,
            BlendMode.NORMAL,
            True,
            Compression.ZIP,
            mask=mask_pattern(0),
        ),
        LayerSpec(
            "ZIP 蒙版关闭 🚫",
            pattern(32, 1),
            173,
            BlendMode.MULTIPLY,
            True,
            Compression.ZIP,
            mask=mask_pattern(1),
            mask_enabled=False,
        ),
        LayerSpec(
            "ZIP 裁剪一 · 丝带 🎗️",
            pattern(32, 2),
            91,
            BlendMode.SCREEN,
            True,
            Compression.ZIP,
            mask=mask_pattern(2),
            clipped=True,
        ),
        LayerSpec(
            "ZIP 裁剪二 · 星尘 ✨",
            pattern(32, 3),
            201,
            BlendMode.OVERLAY,
            True,
            Compression.ZIP,
            mask=mask_pattern(3),
            clipped=True,
        ),
        LayerSpec(
            "ZIP 隐藏 HDR · 透明 RGB",
            zip_hidden,
            137,
            BlendMode.DIFFERENCE,
            False,
            Compression.ZIP,
        ),
    ]
    psb_hidden = pattern(32, 14)
    psb_hidden[0, 0] = (-0.0, 9.5, -3.25, 0.0)
    psb_hidden[0, 1] = (-4.5, 2.75, 13.0, 0.0)
    psb_hidden[1, 0] = (5.25, -0.0, -7.5, 0.0)
    psb_layers = [
        LayerSpec(
            "PSB 底色 · 银河 🌌",
            pattern(32, 10),
            255,
            BlendMode.NORMAL,
            True,
            Compression.ZIP_WITH_PREDICTION,
            mask=mask_pattern(10),
        ),
        LayerSpec(
            "PSB 屏蔽蒙版 🚧",
            pattern(32, 11),
            149,
            BlendMode.MULTIPLY,
            True,
            Compression.ZIP_WITH_PREDICTION,
            mask=mask_pattern(11),
            mask_enabled=False,
        ),
        LayerSpec(
            "PSB 裁剪一 · 光带 🌠",
            pattern(32, 12),
            83,
            BlendMode.SCREEN,
            True,
            Compression.ZIP_WITH_PREDICTION,
            mask=mask_pattern(12),
            clipped=True,
        ),
        LayerSpec(
            "PSB 裁剪二 · 粒子 🪐",
            pattern(32, 13),
            223,
            BlendMode.OVERLAY,
            True,
            Compression.ZIP_WITH_PREDICTION,
            mask=mask_pattern(13),
            clipped=True,
        ),
        LayerSpec(
            "PSB 隐藏 HDR · 透明 RGB",
            psb_hidden,
            255,
            BlendMode.DIFFERENCE,
            False,
            Compression.ZIP_WITH_PREDICTION,
        ),
    ]
    return [
        FixtureSpec("layered8", 8, layered8),
        FixtureSpec("layered16", 16, layered16),
        FixtureSpec("hdr32", 32, hdr_layers),
        FixtureSpec("flat16", 16, [], flat),
        FixtureSpec("zip32", 32, zip_layers, version=1, preview_compression=Compression.ZIP),
        FixtureSpec(
            "psb32zip",
            32,
            psb_layers,
            version=2,
            preview_compression=Compression.ZIP_WITH_PREDICTION,
        ),
    ]


def encode_plane(pixels: np.ndarray, depth: int) -> bytes:
    if depth == 8:
        return np.asarray(pixels, dtype=np.uint8).tobytes()
    if depth == 16:
        return np.asarray(pixels, dtype=">u2").tobytes()
    if depth == 32:
        return np.asarray(pixels, dtype=">f4").tobytes()
    raise ValueError(f"unsupported fixture depth {depth}")


def normalized_pixels(pixels: np.ndarray, depth: int) -> np.ndarray:
    if depth == 32:
        return np.asarray(pixels, dtype=np.float32)
    scale = np.float32(255 if depth == 8 else 65535)
    return np.asarray(pixels, dtype=np.float32) / scale


def srgb_to_linear(pixels: np.ndarray) -> np.ndarray:
    values = np.asarray(pixels, dtype=np.float64)
    linear = np.where(
        values <= 0.04045,
        values / 12.92,
        ((values + 0.055) / 1.055) ** 2.4,
    )
    return linear.astype(np.float32)


def expected_export_pixels(pixels: np.ndarray, depth: int) -> np.ndarray:
    decoded = normalized_pixels(pixels, depth)
    if depth == 32:
        return decoded
    expected = decoded.copy()
    expected[..., :3] = srgb_to_linear(decoded[..., :3])
    return expected


def blend_reference(source: np.ndarray, destination: np.ndarray, mode: str) -> np.ndarray:
    src = np.asarray(source, dtype=np.float64)
    dst = np.asarray(destination, dtype=np.float64)
    with np.errstate(divide="ignore", invalid="ignore", over="ignore"):
        if mode == "NORMAL":
            return src
        if mode == "MULTIPLY":
            return src * dst
        if mode == "SCREEN":
            return src + dst - src * dst
        if mode == "OVERLAY":
            return np.where(dst <= 0.5, 2.0 * src * dst, 1.0 - 2.0 * (1.0 - src) * (1.0 - dst))
        if mode == "LIGHTEN":
            return np.maximum(src, dst)
        if mode == "DARKEN":
            return np.minimum(src, dst)
        if mode == "DIFFERENCE":
            return np.abs(src - dst)
        if mode == "COLOR_DODGE":
            return np.where(dst <= 0.0, 0.0, np.minimum(dst / (1.0 - src), np.finfo(np.float32).max))
        if mode == "COLOR_BURN":
            return np.where(dst >= 1.0, 1.0, 1.0 - np.minimum((1.0 - dst) / np.maximum(src, np.finfo(np.float32).eps), 1.0))
        if mode == "SOFT_LIGHT":
            low = dst - (1.0 - 2.0 * src) * dst * (1.0 - dst)
            curve = np.where(dst <= 0.25, ((16.0 * dst - 12.0) * dst + 4.0) * dst, np.sqrt(dst))
            high = dst + (2.0 * src - 1.0) * (curve - dst)
            return np.where(src <= 0.5, low, high)
        if mode == "HARD_LIGHT":
            return np.where(src <= 0.5, 2.0 * src * dst, 1.0 - 2.0 * (1.0 - src) * (1.0 - dst))
        if mode == "EXCLUSION":
            return src + dst - 2.0 * src * dst
    raise VerificationError(f"unsupported reference blend mode {mode}")


def expected_composite(spec: FixtureSpec) -> np.ndarray:
    height, width = spec.size[1], spec.size[0]
    output = np.zeros((height, width, 4), dtype=np.float64)
    if spec.flat_pixels is not None:
        rgb = srgb_to_linear(normalized_pixels(spec.flat_pixels, spec.depth))
        output[..., :3] = rgb
        output[..., 3] = 1.0
        return output.astype(np.float32)
    previous_clip = np.ones((height, width), dtype=np.float64)
    previous_clipped = False
    for index, layer in enumerate(spec.layers):
        source = expected_export_pixels(layer.pixels, spec.depth).astype(np.float64)
        own_alpha = source[..., 3] * (float(layer.opacity) / 255.0)
        if layer.mask is not None and layer.mask_enabled:
            own_alpha *= np.asarray(layer.mask, dtype=np.float64)
        clipped = bool(layer.clipped and index > 0 and spec.layers[index - 1].visible)
        if not layer.visible:
            previous_clipped = False
            continue
        if layer.opacity == 0:
            previous_clipped = clipped
            continue
        if clipped:
            base = spec.layers[index - 1]
            base_pixels = expected_export_pixels(base.pixels, spec.depth).astype(np.float64)
            base_alpha = base_pixels[..., 3] * (float(base.opacity) / 255.0)
            if base.mask is not None and base.mask_enabled:
                base_alpha *= np.asarray(base.mask, dtype=np.float64)
            clip = base_alpha * (previous_clip if previous_clipped else 1.0)
            previous_clip = clip
            own_alpha = own_alpha * clip
            previous_clipped = True
        else:
            previous_clipped = False
        source[..., 3] = own_alpha
        source_alpha = source[..., 3]
        destination_alpha = output[..., 3].copy()
        retained = destination_alpha * (1.0 - source_alpha)
        alpha = source_alpha + retained
        normal = layer.blend.name == "NORMAL"
        if normal:
            mixed = source[..., :3]
        else:
            overlap = blend_reference(source[..., :3], output[..., :3], layer.blend.name)
            mixed = source[..., :3] * (1.0 - destination_alpha[..., None]) + overlap * destination_alpha[..., None]
        active = source_alpha > 0.0
        copy = active & ((destination_alpha == 0.0) | ((source_alpha == 1.0) & normal))
        source_weight = np.divide(source_alpha, alpha, out=np.zeros_like(alpha), where=active)
        retained_weight = np.divide(retained, alpha, out=np.zeros_like(alpha), where=active)
        rgb = mixed * source_weight[..., None] + output[..., :3] * retained_weight[..., None]
        output[..., :3] = np.where(active[..., None], rgb, output[..., :3])
        output[..., :3] = np.where(copy[..., None], source[..., :3], output[..., :3])
        output[..., 3] = np.where(active, alpha, destination_alpha)
        output[..., 3] = np.where(copy, source_alpha, output[..., 3])
    return output.astype(np.float32)


def verify_clipping_oracle_contract() -> dict[str, Any]:
    """Check mask and clipping math against hand-computed one-pixel values."""
    base = np.array([[[0.2, 0.4, 0.6, 0.5]]], dtype=np.float32)
    clip1 = np.array([[[1.0, 0.0, 0.0, 0.5]]], dtype=np.float32)
    clip2 = np.array([[[0.0, 1.0, 0.0, 1.0]]], dtype=np.float32)
    mask = np.array([[0.5]], dtype=np.float32)
    spec = FixtureSpec(
        "oracle",
        32,
        [
            LayerSpec("base", base, 255, BlendMode.NORMAL, True, Compression.RAW, mask=mask),
            LayerSpec("clip1", clip1, 255, BlendMode.NORMAL, True, Compression.RAW, clipped=True),
            LayerSpec("clip2", clip2, 255, BlendMode.NORMAL, True, Compression.RAW, clipped=True),
        ],
    )
    actual = expected_composite(spec)[0, 0]
    # Base alpha is 0.5 * 0.5 = 0.25. Clip 1 has effective alpha
    # 0.5 * 0.25 = 0.125. Clip 2 inherits that clip and its immediate
    # base alpha (0.5), so its effective alpha is also 0.125.
    first = np.array([1.0, 0.0, 0.0]) * (4.0 / 11.0) + np.array([0.2, 0.4, 0.6]) * (7.0 / 11.0)
    expected = np.array(
        [
            *(np.array([0.0, 1.0, 0.0]) * (32.0 / 109.0) + first * (77.0 / 109.0)),
            109.0 / 256.0,
        ],
        dtype=np.float32,
    )
    metrics = compare_pixels(actual, expected, "clipping oracle one-pixel composite", exact=False, atol=1e-7, rtol=1e-7)
    disabled = replace(
        spec,
        layers=[replace(spec.layers[0], mask_enabled=False), *spec.layers[1:]],
    )
    disabled_alpha = float(expected_composite(disabled)[0, 0, 3])
    require(disabled_alpha == 0.71875, f"disabled mask changed clipping math: alpha {disabled_alpha}")
    unclipped = replace(
        spec,
        layers=[spec.layers[0], replace(spec.layers[1], clipped=False), replace(spec.layers[2], clipped=False)],
    )
    unclipped_alpha = float(expected_composite(unclipped)[0, 0, 3])
    require(unclipped_alpha == 1.0, f"unclipped control unexpectedly has alpha {unclipped_alpha}")
    return {
        **metrics,
        "masked_base_alpha": 0.25,
        "disabled_mask_alpha": disabled_alpha,
        "unclipped_alpha": unclipped_alpha,
        "consecutive_clips_inherit_previous": True,
    }


def replace_layer_channels(
    layer: Any,
    pixels: np.ndarray,
    depth: int,
    compression: Any,
    version: int = 1,
) -> None:
    """Install arbitrary 8/16/32-bit RGBA planes into a psd-tools layer."""
    height, width = pixels.shape[:2]
    channels = ChannelDataList()
    infos = []
    for index in range(4):
        raw = encode_plane(pixels[..., index], depth)
        encoded = compress(raw, compression, width, height, depth, version=version)
        channels.append(ChannelData(compression, encoded))
        channel_id = ChannelID(index) if index < 3 else ChannelID.TRANSPARENCY_MASK
        infos.append(ChannelInfo(channel_id, len(encoded) + 2))
    # Keep the ChannelDataList object identity: psd-tools' layer-info tree
    # already references it.  ChannelInfo lives on the shared LayerRecord.
    while len(layer._channels):
        layer._channels.pop()
    layer._channels.extend(channels)
    layer._record.channel_info[:] = infos


def replace_layer_mask(
    layer: Any,
    mask: np.ndarray,
    mask_enabled: bool,
    depth: int,
    compression: Any,
    version: int,
) -> None:
    """Attach full-document pixel mask data, including the disabled flag."""
    height, width = mask.shape
    encoded = compress(
        encode_plane(mask, depth),
        compression,
        width,
        height,
        depth,
        version=version,
    )
    layer._channels.append(ChannelData(compression, encoded))
    layer._record.channel_info.append(ChannelInfo(ChannelID.USER_LAYER_MASK, len(encoded) + 2))
    layer._record.mask_data = MaskData(
        top=0,
        left=0,
        bottom=height,
        right=width,
        background_color=0,
        flags=MaskFlags(mask_disabled=not mask_enabled),
    )


def write_fixture(spec: FixtureSpec, path: Path) -> None:
    width, height = spec.size
    require(spec.version in (1, 2), f"{spec.stem}: unsupported PSD version {spec.version}")
    psd = PSDImage.new("RGB", (width, height), depth=spec.depth)
    # PSB uses 64-bit layer/channel length fields throughout psd-tools'
    # low-level writer.  Set this before encoding RLE/ZIP-prediction data.
    psd._record.header.version = spec.version
    if spec.flat_pixels is not None:
        compression = spec.preview_compression or Compression.RLE
        psd._record.image_data.compression = compression
        psd._record.image_data.set_data(
            [encode_plane(spec.flat_pixels[..., channel], spec.depth) for channel in range(3)],
            psd._record.header,
        )
    else:
        for layer_spec in spec.layers:
            if layer_spec.mask is not None:
                require(
                    layer_spec.mask.shape == (height, width),
                    f"{spec.stem}: mask shape {layer_spec.mask.shape} != {(height, width)}",
                )
                require(
                    bool(np.all(np.isfinite(layer_spec.mask))),
                    f"{spec.stem}: mask contains non-finite values",
                )
                require(
                    bool(np.all((layer_spec.mask >= 0.0) & (layer_spec.mask <= 1.0))),
                    f"{spec.stem}: mask values must be in [0, 1]",
                )
            layer = psd.create_pixel_layer(
                Image.new("RGB", (width, height), (0, 0, 0)),
                name=layer_spec.name,
                compression=layer_spec.compression,
                opacity=layer_spec.opacity,
                blend_mode=layer_spec.blend,
            )
            layer.visible = layer_spec.visible
            layer._record.clipping = Clipping.NON_BASE if layer_spec.clipped else Clipping.BASE
            replace_layer_channels(
                layer,
                layer_spec.pixels,
                spec.depth,
                layer_spec.compression,
                version=spec.version,
            )
            if layer_spec.mask is not None:
                replace_layer_mask(
                    layer,
                    layer_spec.mask,
                    layer_spec.mask_enabled,
                    spec.depth,
                    layer_spec.compression,
                    spec.version,
                )
        preview = next(
            (layer.pixels[..., :3] for layer in reversed(spec.layers) if layer.visible),
            np.zeros((height, width, 3), dtype={8: np.uint8, 16: np.uint16, 32: np.float32}[spec.depth]),
        )
        psd._record.image_data.compression = spec.preview_compression or Compression.RAW
        psd._record.image_data.set_data(
            [encode_plane(preview[..., channel], spec.depth) for channel in range(3)],
            psd._record.header,
        )
    # The merged preview and channel planes were written explicitly above.
    # Saving must not ask Pillow/psd-tools to recompute a 16/32-bit composite.
    psd._updated = False
    psd.save(str(path), encoding=JSON_ENCODING)


def open_psd(path: Path) -> Any:
    if PSDImage is None:
        raise VerificationError("psd-tools is unavailable")
    return PSDImage.open(str(path), encoding=JSON_ENCODING)


def read_composite(psd: Any) -> np.ndarray:
    planes = psd._record.image_data.get_data(psd._record.header, split=True)
    if isinstance(planes, bytes):
        planes = [planes]
    height, width, depth = int(psd.height), int(psd.width), int(psd.depth)
    dtype = {8: np.uint8, 16: ">u2", 32: ">f4"}[depth]
    arrays = [np.frombuffer(plane, dtype=dtype).reshape(height, width) for plane in planes]
    composite = np.stack(arrays, axis=-1)
    if depth == 8:
        composite = composite.astype(np.float32) / np.float32(255.0)
    elif depth == 16:
        composite = composite.astype(np.float32) / np.float32(65535.0)
    else:
        composite = composite.astype(np.float32)
    return np.ascontiguousarray(composite)


def normalize_name(value: str) -> str:
    try:
        return value.encode("utf-16", "surrogatepass").decode("utf-16")
    except UnicodeDecodeError:
        return value


def take_snapshot(path: Path) -> PsdSnapshot:
    psd = open_psd(path)
    layer_info = psd._record.layer_and_mask_information.layer_info
    channel_data = [] if layer_info is None else list(layer_info.channel_image_data)
    layers = []
    for index, layer in enumerate(psd):
        pixels = layer.numpy()
        require(pixels is not None, f"{path.name}: layer {index} has no pixel data")
        compressions = [item.compression.name for item in channel_data[index]]
        mask = None
        mask_enabled = False
        if layer.mask is not None:
            mask_enabled = not bool(layer.mask.disabled)
            mask_pixels = layer.numpy("mask", real_mask=False)
            require(mask_pixels is not None, f"{path.name}: layer {index} has no mask pixels")
            mask = np.asarray(mask_pixels, dtype=np.float32)
            if mask.shape == (int(layer.height), int(layer.width), 1):
                mask = mask[..., 0]
            require(
                mask.shape == (int(layer.height), int(layer.width)),
                f"{path.name}: layer {index} mask shape {mask.shape} is invalid",
            )
        layers.append(
            PsdLayerSnapshot(
                name=normalize_name(layer.name),
                visible=bool(layer.visible),
                opacity=int(layer.opacity),
                blend=layer.blend_mode.name,
                pixels=np.asarray(pixels, dtype=np.float32),
                compressions=compressions,
                mask=mask,
                mask_enabled=mask_enabled,
                clipped=bool(layer.clipping),
            )
        )
    composite = read_composite(psd)
    composite_compression = psd._record.image_data.compression.name
    return PsdSnapshot(
        version=int(psd.version),
        depth=int(psd.depth),
        size=(int(psd.width), int(psd.height)),
        layers=layers,
        composite=composite,
        composite_compression=composite_compression,
    )


def compare_pixels(
    actual: np.ndarray,
    expected: np.ndarray,
    label: str,
    exact: bool,
    atol: float = 0.0,
    rtol: float = 0.0,
) -> dict[str, Any]:
    actual = np.asarray(actual, dtype=np.float32)
    expected = np.asarray(expected, dtype=np.float32)
    require(actual.shape == expected.shape, f"{label}: shape {actual.shape} != {expected.shape}")
    if exact:
        actual_bits = np.ascontiguousarray(actual).view(np.uint32)
        expected_bits = np.ascontiguousarray(expected).view(np.uint32)
        mismatches = int(np.count_nonzero(actual_bits != expected_bits))
        if mismatches:
            delta = np.abs(actual.astype(np.float64) - expected.astype(np.float64))
            index = np.unravel_index(int(np.argmax(delta)), delta.shape)
            raise VerificationError(
                f"{label}: {mismatches} float32 bit mismatches; max abs {float(delta.max()):.9g} "
                f"at {index}, actual {float(actual[index])!r}, expected {float(expected[index])!r}"
            )
        return {"bit_mismatches": 0, "max_abs_error": 0.0}
    delta = np.abs(actual.astype(np.float64) - expected.astype(np.float64))
    max_abs = float(delta.max()) if delta.size else 0.0
    if not np.allclose(actual, expected, atol=atol, rtol=rtol):
        index = np.unravel_index(int(np.argmax(delta)), delta.shape)
        raise VerificationError(
            f"{label}: max abs {max_abs:.9g} at {index}, actual {float(actual[index])!r}, "
            f"expected {float(expected[index])!r}, atol {atol:g}, rtol {rtol:g}"
        )
    return {"max_abs_error": max_abs, "atol": atol, "rtol": rtol}


def source_tolerance(depth: int) -> tuple[float, float]:
    if depth == 8:
        return 5e-6, 5e-6
    if depth == 16:
        return 5e-7, 5e-7
    return 0.0, 0.0


def verify_source_snapshot(spec: FixtureSpec, snapshot: PsdSnapshot) -> dict[str, Any]:
    label = f"fixture {spec.stem}"
    require(snapshot.version == spec.version, f"{label}: version {snapshot.version} != {spec.version}")
    require(snapshot.depth == spec.depth, f"{label}: depth {snapshot.depth} != {spec.depth}")
    require(snapshot.size == spec.size, f"{label}: size {snapshot.size} != {spec.size}")
    expected_preview = spec.preview_compression or (
        Compression.RLE if spec.flat_pixels is not None else Compression.RAW
    )
    require(
        snapshot.composite_compression == expected_preview.name,
        f"{label}: preview compression {snapshot.composite_compression} != {expected_preview.name}",
    )
    if spec.flat_pixels is not None:
        require(not snapshot.layers, f"{label}: flat fixture unexpectedly has layers")
        expected = normalized_pixels(spec.flat_pixels, spec.depth)
        metrics = compare_pixels(
            snapshot.composite,
            expected,
            f"{label} composite",
            exact=spec.depth == 32,
            atol=1e-7,
            rtol=1e-7,
        )
        return {"representation": "layerless", "composite": metrics}

    require(len(snapshot.layers) == len(spec.layers), f"{label}: layer count changed")
    layer_metrics = []
    for index, (actual, expected) in enumerate(zip(snapshot.layers, spec.layers)):
        layer_label = f"{label} layer {index} {expected.name!r}"
        require(actual.name == expected.name, f"{layer_label}: name {actual.name!r} != {expected.name!r}")
        require(actual.visible == expected.visible, f"{layer_label}: visibility changed")
        require(actual.opacity == expected.opacity, f"{layer_label}: opacity changed")
        require(actual.blend == expected.blend.name, f"{layer_label}: blend {actual.blend} != {expected.blend.name}")
        require(actual.clipped == expected.clipped, f"{layer_label}: clipping changed")
        require(
            actual.pixels.shape == (HEIGHT, WIDTH, 4),
            f"{layer_label}: expected RGBA, got {actual.pixels.shape}",
        )
        require(
            actual.compressions and all(name == expected.compression.name for name in actual.compressions),
            f"{layer_label}: compression {actual.compressions} != {expected.compression.name}",
        )
        metrics = compare_pixels(
            actual.pixels,
            normalized_pixels(expected.pixels, spec.depth),
            layer_label,
            exact=spec.depth == 32,
            atol=1e-7,
            rtol=1e-7,
        )
        mask_metrics = None
        if expected.mask is None:
            require(actual.mask is None, f"{layer_label}: unexpected layer mask")
            require(not actual.mask_enabled, f"{layer_label}: mask enabled without mask pixels")
        else:
            require(actual.mask is not None, f"{layer_label}: layer mask pixels are missing")
            require(actual.mask_enabled == expected.mask_enabled, f"{layer_label}: mask enabled state changed")
            mask_metrics = compare_pixels(
                actual.mask,
                expected.mask,
                f"{layer_label} mask",
                exact=spec.depth == 32,
                atol=1e-7,
                rtol=1e-7,
            )
        layer_result = {
            "name": actual.name,
            "compression": expected.compression.name,
            "mask_enabled": actual.mask_enabled,
            "clipped": actual.clipped,
            **metrics,
        }
        if mask_metrics is not None:
            layer_result["mask"] = mask_metrics
        layer_metrics.append(layer_result)
    return {"representation": "layered", "layers": layer_metrics}


def verify_export_snapshot(spec: FixtureSpec, snapshot: PsdSnapshot) -> dict[str, Any]:
    label = f"export {spec.stem}"
    require(snapshot.version == spec.version, f"{label}: exported version {snapshot.version} != {spec.version}")
    require(snapshot.depth == 32, f"{label}: exported depth {snapshot.depth} != 32")
    require(snapshot.size == spec.size, f"{label}: exported size {snapshot.size} != {spec.size}")
    atol, rtol = source_tolerance(spec.depth)
    exact = spec.depth == 32
    if spec.flat_pixels is not None:
        expected_rgb = srgb_to_linear(normalized_pixels(spec.flat_pixels, spec.depth))
        expected_rgba = np.concatenate((expected_rgb, np.ones((HEIGHT, WIDTH, 1), dtype=np.float32)), axis=2)
        actual_composite = snapshot.composite
        if actual_composite.shape[2] == 3:
            actual_composite = np.concatenate((actual_composite, np.ones((HEIGHT, WIDTH, 1), dtype=np.float32)), axis=2)
        composite_metrics = compare_pixels(
            actual_composite,
            expected_rgba,
            f"{label} composite",
            exact=False,
            atol=max(atol, 2e-6),
            rtol=max(rtol, 2e-6),
        )
        if not snapshot.layers:
            metrics = compare_pixels(
                snapshot.composite[..., :3],
                expected_rgb,
                f"{label} layerless composite",
                exact=False,
                atol=atol,
                rtol=rtol,
            )
            return {"representation": "layerless", "composite": metrics, "composite_rgba": composite_metrics}
        require(len(snapshot.layers) == 1, f"{label}: flat input exported with {len(snapshot.layers)} layers")
        layer = snapshot.layers[0]
        require(layer.visible, f"{label}: flat background layer is hidden")
        require(layer.opacity == 255, f"{label}: flat background opacity {layer.opacity} != 255")
        require(layer.blend == BlendMode.NORMAL.name, f"{label}: flat background blend {layer.blend} != normal")
        require(layer.mask is None, f"{label}: flat background unexpectedly has a mask")
        require(not layer.mask_enabled, f"{label}: flat background mask is unexpectedly enabled")
        require(not layer.clipped, f"{label}: flat background is unexpectedly clipped")
        require(layer.pixels.shape[:2] == (HEIGHT, WIDTH), f"{label}: flat layer dimensions changed")
        if layer.pixels.shape[2] == 4:
            expected = np.concatenate((expected_rgb, np.ones((HEIGHT, WIDTH, 1), dtype=np.float32)), axis=2)
        else:
            require(layer.pixels.shape[2] == 3, f"{label}: flat layer has {layer.pixels.shape[2]} channels")
            expected = expected_rgb
        metrics = compare_pixels(layer.pixels, expected, f"{label} flat layer", exact=False, atol=atol, rtol=rtol)
        return {"representation": "single-layer", "name": layer.name, "pixels": metrics}

    require(len(snapshot.layers) == len(spec.layers), f"{label}: layer count {len(snapshot.layers)} != {len(spec.layers)}")
    layer_metrics = []
    for index, (actual, expected) in enumerate(zip(snapshot.layers, spec.layers)):
        layer_label = f"{label} layer {index} {expected.name!r}"
        require(actual.name == expected.name, f"{layer_label}: name {actual.name!r} != {expected.name!r}")
        require(actual.visible == expected.visible, f"{layer_label}: visibility changed")
        require(actual.opacity == expected.opacity, f"{layer_label}: opacity {actual.opacity} != {expected.opacity}")
        require(actual.blend == expected.blend.name, f"{layer_label}: blend {actual.blend} != {expected.blend.name}")
        require(actual.clipped == expected.clipped, f"{layer_label}: clipping changed")
        require(actual.pixels.shape == (HEIGHT, WIDTH, 4), f"{layer_label}: expected RGBA, got {actual.pixels.shape}")
        metrics = compare_pixels(
            actual.pixels,
            expected_export_pixels(expected.pixels, spec.depth),
            layer_label,
            exact=exact,
            atol=atol,
            rtol=rtol,
        )
        mask_metrics = None
        if expected.mask is None:
            require(actual.mask is None, f"{layer_label}: unexpected layer mask")
            require(not actual.mask_enabled, f"{layer_label}: mask enabled without mask pixels")
        else:
            require(actual.mask is not None, f"{layer_label}: layer mask pixels are missing")
            require(actual.mask_enabled == expected.mask_enabled, f"{layer_label}: mask enabled state changed")
            mask_metrics = compare_pixels(
                actual.mask,
                expected.mask,
                f"{layer_label} mask",
                exact=exact,
                atol=atol,
                rtol=rtol,
            )
        layer_result = {
            "name": actual.name,
            "mask_enabled": actual.mask_enabled,
            "clipped": actual.clipped,
            **metrics,
        }
        if mask_metrics is not None:
            layer_result["mask"] = mask_metrics
        layer_metrics.append(layer_result)
    composite_metrics = compare_pixels(
        snapshot.composite,
        expected_composite(spec),
        f"{label} composite",
        exact=False,
        atol=max(atol, 2e-6),
        rtol=max(rtol, 2e-6),
    )
    return {"representation": "layered", "layers": layer_metrics, "composite": composite_metrics}


def verify_hdr_fixture_properties(spec: FixtureSpec, snapshot: PsdSnapshot) -> dict[str, Any]:
    require(spec.depth == 32, "HDR property check requires a 32-bit fixture")
    hidden = snapshot.layers[-1]
    transparent = hidden.pixels[..., 3] == 0.0
    hidden_rgb = hidden.pixels[..., :3][transparent]
    require(hidden_rgb.size > 0, "HDR hidden layer has no fully transparent pixels")
    require(bool(np.any(hidden_rgb < 0.0)), "HDR transparent hidden RGB lost negative values")
    require(bool(np.any(hidden_rgb > 1.0)), "HDR transparent hidden RGB lost values above 1")
    require(
        bool(np.any((hidden_rgb == 0.0) & np.signbit(hidden_rgb))),
        "HDR transparent hidden RGB lost negative zero",
    )
    all_rgb = np.concatenate([layer.pixels[..., :3].reshape(-1, 3) for layer in snapshot.layers], axis=0)
    require(bool(np.any(all_rgb < 0.0)), "HDR fixture has no negative RGB")
    require(bool(np.any(all_rgb > 1.0)), "HDR fixture has no RGB above 1")
    return {
        "negative_rgb_samples": int(np.count_nonzero(all_rgb < 0.0)),
        "above_one_rgb_samples": int(np.count_nonzero(all_rgb > 1.0)),
        "transparent_hidden_rgb_samples": int(hidden_rgb.shape[0]),
        "negative_zero_preserved": True,
    }


def verify_snapshots_equal(first: PsdSnapshot, second: PsdSnapshot) -> dict[str, Any]:
    require(first.version == second.version, "second-round PSD version changed")
    require(first.depth == second.depth, "second-round PSD depth changed")
    require(first.size == second.size, "second-round PSD size changed")
    require(len(first.layers) == len(second.layers), "second-round layer count changed")
    if not first.layers:
        compare_pixels(second.composite, first.composite, "second-round composite", exact=True)
        return {"representation": "layerless", "exact": True}
    compare_pixels(second.composite, first.composite, "second-round composite", exact=True)
    for index, (left, right) in enumerate(zip(first.layers, second.layers)):
        label = f"second-round layer {index}"
        require(left.name == right.name, f"{label}: name/order changed")
        require(left.visible == right.visible, f"{label}: visibility changed")
        require(left.opacity == right.opacity, f"{label}: opacity changed")
        require(left.blend == right.blend, f"{label}: blend changed")
        require(left.clipped == right.clipped, f"{label}: clipping changed")
        require(left.mask_enabled == right.mask_enabled, f"{label}: mask enabled state changed")
        if left.mask is None:
            require(right.mask is None, f"{label}: second-round mask pixels appeared")
        else:
            require(right.mask is not None, f"{label}: second-round mask pixels disappeared")
            compare_pixels(right.mask, left.mask, f"{label} mask", exact=True)
        compare_pixels(right.pixels, left.pixels, label, exact=True)
    return {"representation": "layered", "layers": len(first.layers), "exact": True}


def invoke_convert(binary: Path, source: Path, output: Path, timeout: float) -> Invocation:
    require(source.is_file(), f"missing input {source}")
    input_before = sha256_file(source)
    output_before = sha256_file(output) if output.is_file() else None
    output_existed = output.exists()
    timed_out = False
    try:
        result = subprocess.run(
            [str(binary), "convert", str(output), str(source)],
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        returncode = int(result.returncode)
        stdout = result.stdout
        stderr = result.stderr
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        returncode = -1
        stdout = exc.stdout or ""
        stderr = exc.stderr or ""
        if isinstance(stdout, bytes):
            stdout = stdout.decode("utf-8", "replace")
        if isinstance(stderr, bytes):
            stderr = stderr.decode("utf-8", "replace")
    return Invocation(
        returncode=returncode,
        stdout=stdout,
        stderr=stderr,
        timed_out=timed_out,
        input_hash_before=input_before,
        input_hash_after=sha256_file(source),
        output_hash_before=output_before,
        output_hash_after=sha256_file(output) if output.is_file() else None,
        output_existed_before=output_existed,
        output_exists_after=output.exists(),
    )


def command_detail(invocation: Invocation) -> dict[str, Any]:
    return {
        "returncode": invocation.returncode,
        "input_sha256": invocation.input_hash_before,
        "input_unchanged": invocation.input_hash_before == invocation.input_hash_after,
        "stdout": invocation.stdout[-2000:],
        "stderr": invocation.stderr[-2000:],
    }


def require_success(invocation: Invocation, output: Path) -> None:
    require(not invocation.timed_out, "convert timed out")
    require(invocation.returncode == 0, f"convert failed ({invocation.returncode}): {invocation.stderr[-2000:]}")
    require(output.is_file(), f"convert reported success but did not create {output.name}")
    require(
        invocation.input_hash_before == invocation.input_hash_after,
        "convert modified its input file",
    )


def require_rejected_without_change(invocation: Invocation, output: Path) -> None:
    require(not invocation.timed_out, "rejected convert timed out")
    require(invocation.returncode > 0, f"expected clean rejection, got signal/return code {invocation.returncode}")
    require(
        invocation.input_hash_before == invocation.input_hash_after,
        "rejected convert modified its input file",
    )
    require(
        invocation.output_existed_before == invocation.output_exists_after,
        "rejected convert created or removed its output",
    )
    require(
        invocation.output_hash_before == invocation.output_hash_after,
        "rejected convert replaced its existing output",
    )


def verify_cli_fixture(
    spec: FixtureSpec,
    fixture: Path,
    binary: Path,
    run_dir: Path,
    timeout: float,
    report: CheckReport,
) -> tuple[Path, Path]:
    darkroom = run_dir / f"{spec.stem}.darkroom"
    suffix = fixture_suffix(spec)
    exported = run_dir / f"{spec.stem}.native1{suffix}"
    darkroom2 = run_dir / f"{spec.stem}.round2.darkroom"
    exported2 = run_dir / f"{spec.stem}.native2{suffix}"

    name = f"cli:{spec.stem}:import"
    try:
        invocation = invoke_convert(binary, fixture, darkroom, timeout)
        require_success(invocation, darkroom)
        report.add(name, {**command_detail(invocation), "output_bytes": darkroom.stat().st_size})
    except Exception as exc:
        report.fail(name, exc)
        raise

    name = f"cli:{spec.stem}:export-and-verify"
    try:
        invocation = invoke_convert(binary, darkroom, exported, timeout)
        require_success(invocation, exported)
        snapshot = take_snapshot(exported)
        metrics = verify_export_snapshot(spec, snapshot)
        report.add(name, {**command_detail(invocation), "output_bytes": exported.stat().st_size, **metrics})
    except Exception as exc:
        report.fail(name, exc)
        raise

    name = f"cli:{spec.stem}:second-round"
    try:
        import2 = invoke_convert(binary, exported, darkroom2, timeout)
        require_success(import2, darkroom2)
        export2 = invoke_convert(binary, darkroom2, exported2, timeout)
        require_success(export2, exported2)
        second = take_snapshot(exported2)
        stability = verify_snapshots_equal(snapshot, second)
        report.add(
            name,
            {
                "import": command_detail(import2),
                "export": command_detail(export2),
                "output_bytes": exported2.stat().st_size,
                **stability,
            },
        )
    except Exception as exc:
        report.fail(name, exc)
        raise
    return darkroom, exported


def verify_cli_native_fixture(
    spec: FixtureSpec,
    fixture: Path,
    binary: Path,
    run_dir: Path,
    timeout: float,
    report: CheckReport,
) -> tuple[Path, Path]:
    """Exercise native PSD->PSD or PSB->PSB plus a second semantic round."""
    suffix = fixture_suffix(spec)
    native = run_dir / f"{spec.stem}.direct1{suffix}"
    darkroom = run_dir / f"{spec.stem}.direct.darkroom"
    native2 = run_dir / f"{spec.stem}.direct2{suffix}"
    name = f"cli:{spec.stem}:native-{suffix[1:]}"
    try:
        direct = invoke_convert(binary, fixture, native, timeout)
        require_success(direct, native)
        snapshot = take_snapshot(native)
        metrics = verify_export_snapshot(spec, snapshot)
        import2 = invoke_convert(binary, native, darkroom, timeout)
        require_success(import2, darkroom)
        export2 = invoke_convert(binary, darkroom, native2, timeout)
        require_success(export2, native2)
        second = take_snapshot(native2)
        stability = verify_snapshots_equal(snapshot, second)
        report.add(
            name,
            {
                "direct": command_detail(direct),
                "import": command_detail(import2),
                "export": command_detail(export2),
                "output_bytes": native.stat().st_size,
                "second_round_output_bytes": native2.stat().st_size,
                "export_verification": metrics,
                "second_round": stability,
            },
        )
    except Exception as exc:
        report.fail(name, exc)
        raise
    return darkroom, native


def verify_cli_guards(
    binary: Path,
    run_dir: Path,
    valid_darkroom: Path,
    valid_psd: Path,
    timeout: float,
    report: CheckReport,
) -> None:
    checks = [
        ("cli:guard:overwrite-darkroom", valid_psd, run_dir / "refuse-existing.darkroom", True),
        ("cli:guard:overwrite-psd", valid_darkroom, run_dir / "refuse-existing.psd", True),
        ("cli:guard:overwrite-psb", valid_darkroom, run_dir / "refuse-existing.psb", True),
        ("cli:guard:invalid-psd", run_dir / "invalid.psd", run_dir / "invalid-import.darkroom", False),
        ("cli:guard:invalid-darkroom", run_dir / "invalid.darkroom", run_dir / "invalid-export.psd", False),
    ]
    for name, source, output, preexisting in checks:
        try:
            if name.endswith("invalid-psd"):
                source.write_bytes(b"this is not a PSD document")
            elif name.endswith("invalid-darkroom"):
                source.write_bytes(b"this is not a Darkroom project")
            elif preexisting:
                output.write_bytes(b"existing output must remain byte-identical")
            invocation = invoke_convert(binary, source, output, timeout)
            require_rejected_without_change(invocation, output)
            if not preexisting:
                require(not output.exists(), f"{name}: invalid input produced an output")
            report.add(name, command_detail(invocation))
        except Exception as exc:
            report.fail(name, exc)


def fixture_suffix(spec: FixtureSpec) -> str:
    return ".psb" if spec.version == 2 else ".psd"


def fixture_summary(spec: FixtureSpec, path: Path) -> dict[str, Any]:
    return {
        "name": spec.stem,
        "path": str(path),
        "bytes": path.stat().st_size,
        "sha256": sha256_file(path),
        "depth": spec.depth,
        "version": spec.version,
        "container": "PSB" if spec.version == 2 else "PSD",
        "length_fields": "64-bit" if spec.version == 2 else "32-bit",
        "preview_compression": (
            spec.preview_compression
            or (Compression.RLE if spec.flat_pixels is not None else Compression.RAW)
        ).name,
        "size": list(spec.size),
        "layers": [
            {
                "name": layer.name,
                "visible": layer.visible,
                "opacity": layer.opacity,
                "blend": layer.blend.name,
                "compression": layer.compression.name,
                "mask_present": layer.mask is not None,
                "mask_enabled": layer.mask is not None and layer.mask_enabled,
                "clipped": layer.clipped,
            }
            for layer in spec.layers
        ],
        "representation": "layerless" if spec.flat_pixels is not None else "layered",
    }


def create_run_dir(requested: Optional[Path]) -> tuple[Path, bool]:
    if requested is None:
        return Path(tempfile.mkdtemp(prefix="darkroom-psd-")), True
    root = requested.expanduser().resolve()
    root.mkdir(parents=True, exist_ok=True)
    require(root.is_dir(), f"work directory is not a directory: {root}")
    return Path(tempfile.mkdtemp(prefix="psd-verify-", dir=str(root))), False


def pending_cli_checks() -> list[str]:
    return [
        "PSD/PSB -> Darkroom -> 32-bit PSD/PSB for layered8, layered16, hdr32, flat16, zip32, and psb32zip",
        "ZIP and ZIP-with-prediction channel/preview decoding",
        "exported layer name/order/visibility/opacity/blend/alpha metadata",
        "layer mask pixels and enabled/disabled flags, plus consecutive clipping flags",
        "sRGB-to-linear pixels for 8/16-bit inputs and bit-exact linear HDR pixels",
        "mask- and base-alpha-constrained clipping composite oracle",
        "native PSD -> PSD and PSB -> PSB second-round semantic equality",
        "SHA-256 input immutability for every conversion",
        "existing .darkroom, .psd, and .psb outputs are never overwritten",
        "malformed PSD and Darkroom inputs produce no output",
    ]


def emit(summary: dict[str, Any]) -> None:
    print(json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True))


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, help="Darkroom CLI executable")
    parser.add_argument("--work-dir", type=Path, help="Parent directory for a retained run directory")
    parser.add_argument("--self-test", action="store_true", help="generate and verify fixtures without running the CLI")
    parser.add_argument("--timeout", type=float, default=120.0, help="per-convert timeout in seconds")
    args = parser.parse_args(argv)
    if args.self_test == bool(args.binary):
        parser.error("use exactly one of --self-test or --binary")
    if args.timeout <= 0:
        parser.error("--timeout must be positive")

    if PSD_IMPORT_ERROR is not None:
        emit(
            {
                "status": "error",
                "exit_code": 2,
                "error": f"psd-tools is required: {PSD_IMPORT_ERROR}",
                "install": "python -m pip install psd-tools",
            }
        )
        return 2

    binary = None
    if args.binary is not None:
        binary = args.binary.expanduser().resolve()
        if not binary.is_file() or not os.access(binary, os.X_OK):
            emit({"status": "error", "exit_code": 2, "error": f"not an executable file: {binary}"})
            return 2

    run_dir: Optional[Path] = None
    cleanup = False
    report = CheckReport()
    summaries: list[dict[str, Any]] = []
    try:
        run_dir, cleanup = create_run_dir(args.work_dir)
        fixtures_dir = run_dir / "fixtures"
        fixtures_dir.mkdir()
        specs = fixture_specs()
        snapshots: dict[str, PsdSnapshot] = {}
        for spec in specs:
            path = fixtures_dir / f"{spec.stem}{fixture_suffix(spec)}"
            name = f"fixture:{spec.stem}:psd-tools"
            try:
                write_fixture(spec, path)
                header = path.read_bytes()[:6]
                require(header[:4] == b"8BPS", f"{spec.stem}: missing PSD signature")
                require(
                    int.from_bytes(header[4:6], "big") == spec.version,
                    f"{spec.stem}: raw header version does not match {spec.version}",
                )
                snapshot = take_snapshot(path)
                metrics = verify_source_snapshot(spec, snapshot)
                if any(layer.mask is not None or layer.clipped for layer in spec.layers):
                    composite_image = open_psd(path).composite(
                        force=True,
                        ignore_preview=True,
                        apply_icc=False,
                    )
                    require(
                        composite_image is not None and composite_image.size == spec.size,
                        f"{spec.stem}: psd-tools could not composite the mask/clipping fixture",
                    )
                    assert composite_image is not None
                    metrics["psd_tools_composite"] = {
                        "mode": composite_image.mode,
                        "size": list(composite_image.size),
                    }
                if spec.depth == 32:
                    metrics["hdr_properties"] = verify_hdr_fixture_properties(spec, snapshot)
                snapshots[spec.stem] = snapshot
                summaries.append(fixture_summary(spec, path))
                report.add(name, metrics)
            except Exception as exc:
                report.fail(name, exc)
                raise

        name = "oracle:mask-clipping"
        try:
            report.add(name, verify_clipping_oracle_contract())
        except Exception as exc:
            report.fail(name, exc)
            raise

        if not args.self_test:
            assert binary is not None
            valid_darkroom: Optional[Path] = None
            valid_psd: Optional[Path] = None
            for spec in specs:
                fixture = fixtures_dir / f"{spec.stem}{fixture_suffix(spec)}"
                try:
                    darkroom, exported = verify_cli_fixture(
                        spec,
                        fixture,
                        binary,
                        run_dir,
                        args.timeout,
                        report,
                    )
                    if valid_darkroom is None:
                        valid_darkroom, valid_psd = darkroom, exported
                except Exception:
                    # The focused failing check is already in the report.
                    # Native-format checks below still run independently.
                    pass
                try:
                    darkroom, native = verify_cli_native_fixture(
                        spec,
                        fixture,
                        binary,
                        run_dir,
                        args.timeout,
                        report,
                    )
                    if valid_darkroom is None:
                        valid_darkroom, valid_psd = darkroom, native
                except Exception:
                    # Keep later fixtures independent from this failure.
                    pass
            if valid_darkroom is not None and valid_psd is not None:
                verify_cli_guards(binary, run_dir, valid_darkroom, valid_psd, args.timeout, report)
            else:
                report.fail("cli:guards", "no valid layered8 conversion was available for guard checks")

        exit_code = 1 if report.failures else 0
        summary = {
            "status": "pass" if exit_code == 0 else "fail",
            "exit_code": exit_code,
            "mode": "self-test" if args.self_test else "full",
            "work_dir": str(run_dir),
            "work_dir_retained": not cleanup,
            "binary": str(binary) if binary else None,
            "dependencies": {
                "psd_tools": psd_tools.__version__,
                "numpy": np.__version__,
                "Pillow": Image.__version__,
            },
            "fixtures": summaries,
            "checks": report.checks,
            "failures": report.failures,
            "pending_checks": pending_cli_checks() if args.self_test else [],
        }
        emit(summary)
        return exit_code
    except Exception as exc:
        emit(
            {
                "status": "fail",
                "exit_code": 1,
                "mode": "self-test" if args.self_test else "full",
                "work_dir": str(run_dir) if run_dir else None,
                "work_dir_retained": bool(run_dir and not cleanup),
                "error": str(exc),
                "traceback": traceback.format_exc(),
                "checks": report.checks,
                "failures": report.failures + 1,
            }
        )
        return 1
    finally:
        if cleanup and run_dir is not None:
            shutil.rmtree(run_dir, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Verify the complete Darkroom release asset inventory and SHA256SUMS.txt."""
from __future__ import annotations

import argparse
import hashlib
import re
import tempfile
from pathlib import Path
from typing import Dict, List

VERSION_PATTERN = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")
CHECKSUM_PATTERN = re.compile(r"^([0-9a-fA-F]{64}) ([ *])(.+)$")
CHECKSUM_NAME = "SHA256SUMS.txt"
VERSION_NAME = "VERSION"
ASSET_SUFFIXES = (
    "linux-x86_64.tar.gz",
    "linux-aarch64.tar.gz",
    "linux-amd64.deb",
    "linux-arm64.deb",
    "macos-arm64.dmg",
    "macos-x86_64.dmg",
    "macos-arm64.tar.gz",
    "macos-x86_64.tar.gz",
    "windows-x86_64-setup.exe",
    "windows-aarch64-setup.exe",
    "windows-x86_64.zip",
    "windows-aarch64.zip",
    "android-arm64-v8a.apk",
    "android-armeabi-v7a.apk",
    "android-x86_64.apk",
    "ios-arm64.tar.gz",
    "ios-sim-arm64.tar.gz",
    "ios-sim-x86_64.tar.gz",
    "web-wasm.tar.gz",
)


def expected_assets(version: str) -> List[str]:
    """Return the canonical release filenames for a numeric package version."""
    if not VERSION_PATTERN.fullmatch(version):
        raise ValueError(f"Invalid numeric release version: {version!r}")
    return [f"Darkroom-{version}-{suffix}" for suffix in ASSET_SUFFIXES]


def _sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _validate_version(version: str) -> None:
    if not VERSION_PATTERN.fullmatch(version):
        raise ValueError(f"Invalid numeric release version: {version!r}")


def _validate_assets(directory: Path, version: str, require_checksums: bool) -> List[str]:
    _validate_version(version)
    if not directory.is_dir():
        raise ValueError(f"Release directory does not exist: {directory}")
    names = expected_assets(version)
    allowed = set(names) | {VERSION_NAME, CHECKSUM_NAME}
    actual: List[str] = []
    for path in sorted(directory.iterdir(), key=lambda item: item.name):
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"Release entry must be a regular file: {path.name}")
        actual.append(path.name)
    required = set(names) | {VERSION_NAME}
    if require_checksums:
        required.add(CHECKSUM_NAME)
    missing = sorted(required - set(actual))
    unexpected = sorted(set(actual) - allowed)
    if missing:
        raise ValueError(f"Missing release files: {', '.join(missing)}")
    if unexpected:
        raise ValueError(f"Unexpected release files: {', '.join(unexpected)}")
    for name in names:
        path = directory / name
        if path.stat().st_size == 0:
            raise ValueError(f"Release asset is empty: {name}")
    version_text = (directory / VERSION_NAME).read_text(encoding="utf-8").strip()
    if version_text != version:
        raise ValueError(f"VERSION is {version_text!r}, expected {version!r}")
    return names


def write_checksums(directory: Path, version: str) -> int:
    """Write deterministic SHA256SUMS.txt after validating VERSION and assets."""
    names = _validate_assets(directory, version, require_checksums=False)
    lines = [f"{_sha256(directory / name)}  {name}" for name in sorted(names)]
    (directory / CHECKSUM_NAME).write_text("\n".join(lines) + "\n", encoding="utf-8")
    return len(names)


def _parse_checksums(directory: Path, names: List[str]) -> Dict[str, str]:
    path = directory / CHECKSUM_NAME
    if not path.is_file() or path.is_symlink():
        raise ValueError(f"Missing regular checksum file: {CHECKSUM_NAME}")
    entries: Dict[str, str] = {}
    for line_number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line:
            raise ValueError(f"Blank checksum line at {CHECKSUM_NAME}:{line_number}")
        match = CHECKSUM_PATTERN.fullmatch(line)
        if match is None:
            raise ValueError(f"Malformed checksum line at {CHECKSUM_NAME}:{line_number}")
        digest, _mode, name = match.groups()
        if name in (".", "..") or "/" in name or "\\" in name or "\x00" in name:
            raise ValueError(f"Unsafe checksum path at {CHECKSUM_NAME}:{line_number}: {name!r}")
        if name in entries:
            raise ValueError(f"Duplicate checksum entry: {name}")
        entries[name] = digest.lower()
    expected = set(names)
    missing = sorted(expected - set(entries))
    unexpected = sorted(set(entries) - expected)
    if missing:
        raise ValueError(f"Checksum file is missing: {', '.join(missing)}")
    if unexpected:
        raise ValueError(f"Checksum file has unexpected entries: {', '.join(unexpected)}")
    return entries


def verify_release(directory: Path, version: str) -> int:
    """Validate exact asset names, VERSION, checksums, and every SHA-256 digest."""
    names = _validate_assets(directory, version, require_checksums=True)
    entries = _parse_checksums(directory, names)
    for name in names:
        actual = _sha256(directory / name)
        if actual != entries[name]:
            raise ValueError(f"SHA-256 mismatch for {name}: {actual} != {entries[name]}")
    return len(names)


def _expect_failure(function, *args) -> None:
    try:
        function(*args)
    except ValueError:
        return
    raise AssertionError(f"Expected ValueError from {function.__name__}")


def self_test() -> None:
    """Exercise valid and corrupt release inventories without touching the repo."""
    version = "0.1.0"
    with tempfile.TemporaryDirectory(prefix="darkroom-release-self-test-") as temporary:
        directory = Path(temporary)
        names = expected_assets(version)
        if len(names) != 19 or len(set(names)) != 19:
            raise AssertionError("Expected 19 unique release assets")
        for name in names:
            (directory / name).write_bytes(f"asset:{name}".encode("utf-8"))
        (directory / VERSION_NAME).write_text(version + "\n", encoding="utf-8")
        if write_checksums(directory, version) != 19 or verify_release(directory, version) != 19:
            raise AssertionError("Valid release inventory failed verification")

        first = directory / names[0]
        original = first.read_bytes()
        first.write_bytes(b"corrupt")
        _expect_failure(verify_release, directory, version)
        first.write_bytes(original)

        first.unlink()
        _expect_failure(verify_release, directory, version)
        first.write_bytes(original)

        (directory / "unexpected.txt").write_text("unexpected", encoding="utf-8")
        _expect_failure(verify_release, directory, version)
        (directory / "unexpected.txt").unlink()

        (directory / VERSION_NAME).write_text("0.1.1\n", encoding="utf-8")
        _expect_failure(verify_release, directory, version)
        (directory / VERSION_NAME).write_text(version + "\n", encoding="utf-8")

        checksum_path = directory / CHECKSUM_NAME
        original_checksums = checksum_path.read_text(encoding="utf-8")
        lines = original_checksums.splitlines()
        checksum_path.write_text("\n".join(lines + [lines[0]]) + "\n", encoding="utf-8")
        _expect_failure(verify_release, directory, version)
        checksum_path.write_text(lines[0] + "  ../escape\n" + "\n".join(lines[1:]) + "\n", encoding="utf-8")
        _expect_failure(verify_release, directory, version)
        checksum_path.write_text(original_checksums, encoding="utf-8")
        if verify_release(directory, version) != 19:
            raise AssertionError("Restored release inventory failed verification")
    print("verify_release self-test: ok (19 assets; valid, missing, unexpected, version, digest, duplicate, traversal)")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("directory", nargs="?", type=Path, help="Directory containing release assets")
    parser.add_argument("--version", help="Expected numeric version (defaults to VERSION)")
    parser.add_argument("--write-sha256sums", action="store_true", help="Generate SHA256SUMS.txt before verifying")
    parser.add_argument("--list", action="store_true", help="List expected asset names and exit")
    parser.add_argument("--self-test", action="store_true", help="Run isolated verifier tests and exit")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    directory = args.directory or Path("dist/release-assets")
    try:
        if args.list:
            version = args.version
            if version is None:
                version = (directory / VERSION_NAME).read_text(encoding="utf-8").strip()
            print("\n".join(expected_assets(version)))
            return
        version = args.version
        if version is None:
            version = (directory / VERSION_NAME).read_text(encoding="utf-8").strip()
        if args.write_sha256sums:
            write_checksums(directory, version)
        count = verify_release(directory, version)
    except (OSError, ValueError) as error:
        parser.exit(1, f"error: {error}\n")
    print(f"Verified {count} release assets for {version} in {directory}")


if __name__ == "__main__":
    main()

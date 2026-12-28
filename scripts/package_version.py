#!/usr/bin/env python3
"""Print the euv-darkroom package version from Cargo metadata."""
from __future__ import annotations

import argparse
import json
import re
import subprocess
from pathlib import Path
from typing import Optional

PACKAGE_NAME = "euv-darkroom"
VERSION_PATTERN = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def read_package_version(manifest: Path, expected: Optional[str] = None) -> str:
    """Resolve one numeric euv-darkroom version from the locked Cargo workspace."""
    manifest = manifest.resolve()
    result = subprocess.run(
        [
            "cargo",
            "metadata",
            "--locked",
            "--no-deps",
            "--format-version",
            "1",
            "--manifest-path",
            str(manifest),
        ],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    if result.returncode != 0:
        detail = result.stderr.strip() or result.stdout.strip() or "cargo metadata failed"
        raise ValueError(f"Cannot read {manifest}: {detail}")

    metadata = json.loads(result.stdout)
    versions = [
        package.get("version", "")
        for package in metadata.get("packages", [])
        if package.get("name") == PACKAGE_NAME
    ]
    if len(versions) != 1 or not VERSION_PATTERN.fullmatch(versions[0]):
        raise ValueError(f"Expected one numeric {PACKAGE_NAME} version, got {versions!r}")
    version = versions[0]
    if expected is not None and expected != version:
        raise ValueError(f"Package version {expected!r} does not match {version}")
    return version


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--manifest-path", type=Path, help="Cargo manifest to inspect")
    parser.add_argument("--version", help="Require this exact package version")
    args = parser.parse_args()
    manifest = args.manifest_path or Path(__file__).resolve().parents[1] / "Cargo.toml"
    try:
        print(read_package_version(manifest, args.version))
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f"error: {error}\n")


if __name__ == "__main__":
    main()

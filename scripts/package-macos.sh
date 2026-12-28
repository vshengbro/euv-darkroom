#!/bin/sh
# Build a local ad-hoc signed application; no Apple account is used.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { printf '%s\n' 'macOS is required' >&2; exit 1; }
cargo build --locked --release --bin euv-darkroom --features raw
mkdir -p dist
bundle=dist/Darkroom.app
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 target/release/euv-darkroom "$bundle/Contents/MacOS/Darkroom"
version=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="euv-darkroom"))')
python3 - "$bundle" "$version" <<'PY'
from pathlib import Path
import plistlib, sys
info = dict(CFBundleExecutable="Darkroom", CFBundleName="Darkroom", CFBundlePackageType="APPL",
    CFBundleIdentifier="dev.euv.darkroom", CFBundleShortVersionString=sys.argv[2], CFBundleVersion=sys.argv[2],
    CFBundleIconFile="Darkroom.icns", NSHighResolutionCapable=True, NSPrincipalClass="NSApplication")
(Path(sys.argv[1]) / "Contents" / "Info.plist").write_bytes(plistlib.dumps(info))
PY
icons=target/Darkroom.iconset
mkdir -p "$icons"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" assets/icon.png --out "$icons/icon_${size}x${size}.png" >/dev/null
    twice=$((size*2))
    sips -z "$twice" "$twice" assets/icon.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil --convert icns "$icons" -o "$bundle/Contents/Resources/Darkroom.icns"
plutil -lint "$bundle/Contents/Info.plist"
codesign --force --sign - "$bundle"
codesign --verify --strict --verbose "$bundle"
"$bundle/Contents/MacOS/Darkroom" --headless --software

#!/bin/sh
# Build a local ad-hoc signed application; no Apple account is used.
set -eu
cd "$(dirname "$0")/.."
[ "$(uname)" = Darwin ] || { printf '%s\n' 'macOS is required' >&2; exit 1; }
# Finder launch environment
path=/usr/bin:/bin:/usr/sbin:/sbin
if [ "${DARKROOM_FFMPEG_DIR+x}" = x ]; then
    case "$DARKROOM_FFMPEG_DIR" in
        /*) ;;
        *) printf '%s\n' 'DARKROOM_FFMPEG_DIR must be an absolute path' >&2; exit 1 ;;
    esac
    case "$DARKROOM_FFMPEG_DIR" in
        *:*|*'
'*) printf '%s\n' 'DARKROOM_FFMPEG_DIR must not contain colons or newlines' >&2; exit 1 ;;
    esac
    [ -f "$DARKROOM_FFMPEG_DIR/ffmpeg" ] && [ -x "$DARKROOM_FFMPEG_DIR/ffmpeg" ] || {
        printf '%s\n' 'DARKROOM_FFMPEG_DIR must contain an executable regular ffmpeg file' >&2
        exit 1
    }
    path="$path:$DARKROOM_FFMPEG_DIR"
fi
cargo build --locked --release --bin euv-darkroom --features raw
version=$(cargo metadata --locked --format-version 1 --no-deps | python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="euv-darkroom"))')
mkdir -p dist
stage=$(mktemp -d dist/.darkroom.XXXXXXXX)
bundle=$stage/Darkroom.app
destination=dist/Darkroom.app
cleanup() {
    if [ -e "$stage/previous" ]; then
        if [ -e "$destination" ] || ! mv "$stage/previous" "$destination"; then
            printf 'Previous build retained in %s/previous\n' "$stage" >&2
            return
        fi
    fi
    rm -rf "$stage"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
install -m 755 target/release/euv-darkroom "$bundle/Contents/MacOS/Darkroom"
python3 - "$bundle" "$version" "$path" "${DARKROOM_FFMPEG_DIR-}" <<'PY'
from pathlib import Path
import plistlib, sys
info = dict(CFBundleExecutable="Darkroom", CFBundleName="Darkroom", CFBundlePackageType="APPL",
    CFBundleIdentifier="dev.euv.darkroom", CFBundleShortVersionString=sys.argv[2], CFBundleVersion=sys.argv[2],
    CFBundleIconFile="Darkroom.icns", NSHighResolutionCapable=True, NSPrincipalClass="NSApplication",
    LSEnvironment=dict(PATH=sys.argv[3]))
if sys.argv[4]:
    # A launching terminal can override PATH independently of the app's environment.
    info["LSEnvironment"]["DARKROOM_FFMPEG_DIR"] = sys.argv[4]
(Path(sys.argv[1]) / "Contents" / "Info.plist").write_bytes(plistlib.dumps(info))
PY
icons=$stage/Darkroom.iconset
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
# Only replace a previous build after the new application starts successfully.
if [ -e "$destination" ] || [ -L "$destination" ]; then
    [ ! -L "$destination" ] && [ -f "$destination/Contents/MacOS/Darkroom" ] || {
        printf 'Refusing to replace an unknown destination: %s\n' "$destination" >&2
        exit 1
    }
    mv "$destination" "$stage/previous"
fi
mv "$bundle" "$destination"
rm -rf "$stage/previous"

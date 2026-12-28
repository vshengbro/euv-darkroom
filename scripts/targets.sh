#!/bin/sh
# These checks cover Rust compilation, not signing, linking or device launch.
set -eu
cd "$(dirname "$0")/.."
failed=0
for target in aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-msvc x86_64-unknown-linux-gnu aarch64-apple-ios aarch64-apple-ios-sim aarch64-linux-android aarch64-unknown-linux-ohos wasm32-unknown-unknown; do
    if cargo check --quiet --locked --message-format short --target "$target" --workspace; then
        printf 'OK %s\n' "$target"
    else
        printf 'FAILED %s\n' "$target" >&2
        failed=1
    fi
done
exit "$failed"

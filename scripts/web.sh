#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --release --locked --lib -p euv-darkroom --target wasm32-unknown-unknown
mkdir -p dist/web
wasm-bindgen --target web --out-dir dist/web target/wasm32-unknown-unknown/release/euv_darkroom.wasm
cp web/index.html web/gif-worker.js dist/web/

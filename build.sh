#!/usr/bin/env bash
# Build the static site into dist/. Needs: rustup target wasm32-unknown-unknown.
# wasm-opt (binaryen) is used if present for an extra size cut.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --target wasm32-unknown-unknown
rm -rf dist && mkdir dist
cp web/* dist/
WASM=target/wasm32-unknown-unknown/release/rust_xonix.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals "$WASM" -o dist/xonix.wasm
else
  cp "$WASM" dist/xonix.wasm
fi
VERSION=$(cat dist/index.html dist/xonix.wasm | sha256sum | cut -c1-10)
sed -i "s/VERSION/$VERSION/" dist/sw.js
[ -n "${CNAME:-}" ] && echo "$CNAME" > dist/CNAME
ls -la dist

#!/usr/bin/env bash
# Compila el mapa a WebAssembly y deja la web lista en web/
set -euo pipefail
cd "$(dirname "$0")"
v=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/[^0-9.]/,""); print; exit}' Cargo.lock)
if [ "$(wasm-bindgen --version 2>/dev/null | awk '{print $2}')" != "$v" ]; then
  cargo install wasm-bindgen-cli --version "$v" --locked
fi
cargo build --release -p antares-web --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/release/antares_web.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals --enable-reference-types --enable-multivalue -o web/pkg/x.wasm web/pkg/antares_web_bg.wasm && mv web/pkg/x.wasm web/pkg/antares_web_bg.wasm
fi
ls -la web/pkg

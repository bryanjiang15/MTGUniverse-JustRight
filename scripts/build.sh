#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "$1" in
  phase) export RUSTC_BOOTSTRAP=1 ;; # upstream workspace uses cargo-features codegen-backend
  sa) ;;
  *) exit 2 ;;
esac
manifest="$1/Cargo.toml"
case "$2" in
  native) cargo build --manifest-path "$manifest" --release --locked -j1 --bin "$1-probe" ;;
  web)
    cargo build --manifest-path "$manifest" --release --locked -j1 --lib \
      --target wasm32-unknown-unknown --target-dir "$1/target/web"
    wasm-bindgen --target web --out-dir "out/$1" "$1/target/web/wasm32-unknown-unknown/release/probe.wasm" ;;
  *) exit 2 ;;
esac

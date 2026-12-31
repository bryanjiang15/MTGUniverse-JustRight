#!/usr/bin/env bash
set -eu
export RUSTC_BOOTSTRAP=1
cargo build --manifest-path phase/Cargo.toml --release --locked -j1 --config 'profile.release.package.phase-engine.opt-level=0' --config 'profile.release.package.phase-engine.codegen-units=256' "$@"

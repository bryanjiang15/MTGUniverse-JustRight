#!/usr/bin/env bash
# Diagnostic only. Use after phase-low.sh emitted metadata but failed at codegen.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p out
deps=()
for dir in phase/target/release/build/*/*/out; do deps+=(-L "dependency=$dir"); done
dep() {
  local found=(phase/target/release/build/"$1"/*/out/lib"${1//-/_}"-*.rmeta)
  [[ -f "${found[0]}" ]] || { echo "Missing metadata for $1" >&2; exit 1; }
  echo "${found[0]}"
}
serde=$(dep serde_json)
rustc --edition=2021 --emit metadata --crate-type lib --crate-name common "${deps[@]}" \
  --extern serde_json="$serde" --extern web_time="$(dep web-time)" common/src/lib.rs -o out/libcommon.rmeta
rustc --edition=2021 --emit metadata --crate-type lib --crate-name probe "${deps[@]}" \
  --extern common=out/libcommon.rmeta --extern serde_json="$serde" \
  --extern engine="$(find phase/target/release/build/phase-engine -name 'libengine-*.rmeta' -print -quit)" \
  --extern rand="$(dep rand)" --extern rand_chacha="$(dep rand_chacha)" \
  --extern phase_parser="$(dep phase-parser)" phase/src/lib.rs -o out/libprobe.rmeta

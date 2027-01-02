#!/usr/bin/env bash
# Reuse the adapter's locked native dependencies. Support Cargo build/ and deps/ layouts.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# == 1 && "$1" == phase ]] || exit 2
engine=phase
name=engine
target=${TARGET_RELEASE:-$engine/target/release}
mapfile -t libraries < <(find "$target" -name "lib$name-*.rlib")
if [[ -n ${ACTIVE_ARTIFACTS:-} ]]; then
    mapfile -t libraries < <(jq -r --arg n "$name" 'select(.reason=="compiler-artifact" and .target.name==$n) | .filenames[] | select(endswith(".rlib"))' "$ACTIVE_ARTIFACTS" | sort -u)
fi
if [[ ${#libraries[@]} != 1 ]]; then
    echo "Need one lib$name in $target. Build the locked native adapter first in a clean target." >&2
    exit 2
fi
dependencies=()
for dir in "$target"/build/*/*/out "$target"/deps; do
    if [[ -d "$dir" ]]; then dependencies+=(-L "dependency=$dir"); fi
done
mkdir -p out
rustc --edition=2021 --extern "$name=${libraries[0]}" "${dependencies[@]}" extensions/combat.rs -o "out/x1-$engine"
"out/x1-$engine"

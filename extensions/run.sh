#!/usr/bin/env bash
# Reuse the adapter's locked native dependencies. Support Cargo build/ and deps/ layouts.
set -euo pipefail
cd "$(dirname "$0")/.."
engine=${1:?sa or phase}
case "$engine" in
    sa) name=mtg_engine ;;
    phase) name=engine ;;
    *) exit 2 ;;
esac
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
if [[ "${2:-}" == patched ]]; then
    [[ $engine == sa ]]
    vendor=${VENDOR_SA:-vendor/sa}
    revision=367e63b561c61f12df84745c693f7209cba7f8ff
    [[ $(git -C "$vendor" rev-parse HEAD) == "$revision" ]]
    work=$(mktemp -d "$PWD/out/x1.XXXXXX")
    git -C "$vendor" archive "$revision" crates/mtg-engine | tar -x -C "$work"
    (cd "$work" && GIT_CEILING_DIRECTORIES="$OLDPWD/out" git apply --no-index "$OLDPWD/extensions/nonmarked.patch")
    grep -q "CR 704.5h checks damage dealt" "$work/crates/mtg-engine/src/sba.rs"
    export CARGO_MANIFEST_DIR="$work/crates/mtg-engine"
    for dep in mtg_meter serde serde_json; do
        mapfile -t files < <(find "$target" -name "lib$dep-*.rlib")
        [[ ${#files[@]} == 1 ]] || { echo "Ambiguous or missing dependency $dep" >&2; exit 2; }
        dependencies+=(--extern "$dep=${files[0]}")
    done
    libraries=("$work/libmtg_engine.rlib")
    rustc --edition=2021 --crate-type lib --crate-name mtg_engine \
        "${dependencies[@]}" "$CARGO_MANIFEST_DIR/src/lib.rs" -o "${libraries[0]}"
fi
rustc --edition=2021 --cfg "$engine" --extern "$name=${libraries[0]}" "${dependencies[@]}" extensions/combat.rs -o "out/x1-$engine"
"out/x1-$engine"

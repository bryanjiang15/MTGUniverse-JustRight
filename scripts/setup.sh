#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
fetch() {
  local dir=vendor/$1 url=https://github.com/$2.git rev=$3
  if [[ ! -d $dir/.git ]]; then
    git init -q "$dir"
    git -C "$dir" remote add origin "$url"
    git -C "$dir" fetch --depth=1 origin "$rev"
    git -C "$dir" checkout --detach FETCH_HEAD
  fi
  [[ $(git -C "$dir" rev-parse HEAD) == "$rev" ]] && git -C "$dir" diff --quiet HEAD || {
    echo "Unexpected revision or edits in $dir" >&2
    exit 1
  }
}
fetch phase phase-rs/phase 07a94ce93d303ccb5b3f0de4c3c8cdb9cfb46cfb
fetch sa smallchao/SA-engine 367e63b561c61f12df84745c693f7209cba7f8ff

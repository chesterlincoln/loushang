#!/bin/sh
set -eu
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
rustfmt --edition 2024 --check lib.rs contract.rs example.rs
rustc --edition 2024 -Dwarnings --crate-name continuation --crate-type lib lib.rs --out-dir "$out"
rustc --edition 2024 -Dwarnings --test --extern continuation="$out/libcontinuation.rlib" contract.rs -o "$out/check"
"$out/check"
rustc --edition 2024 -Dwarnings --extern continuation="$out/libcontinuation.rlib" example.rs -o "$out/use"
"$out/use"

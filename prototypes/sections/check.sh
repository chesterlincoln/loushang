#!/bin/sh
set -eu
umask 077
cd prototypes/sections
d=$(mktemp -d)
trap 'rm -f "$d/test" "$d/read"; rmdir "$d"' EXIT
rustc --edition 2024 -D warnings --test contract.rs -o "$d/test"
"$d/test"
rustc --edition 2024 -D warnings example.rs -o "$d/read"
"$d/read"

#!/bin/sh
set -eu
src=prototypes/g04-ai
d=$(sh "$src/prepare.sh")
echo "$d"
cp "$src/contract.rs" "$d/tests/"
cp "$src/example.rs" "$d/examples/"
cp "$src/wire.py" "$d/"
cd "$d"
python3 wire.py
export CARGO_TARGET_DIR="$d/target" CARGO_BUILD_BUILD_DIR="$d/target"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu > /dev/null
cargo test --frozen --test contract --test observe
cargo clippy --frozen --test contract --example example -- -D warnings
cargo build --frozen --example example
env -i target/debug/examples/example >output
cat output
if env -i target/debug/examples/example >/dev/full; then exit 1; else test "$?" = 1; fi
sha256sum Cargo.lock tests/contract.rs examples/example.rs sdk/src/ai/invoke/runtime.rs sdk/src/ai/invoke/monitor.rs target/debug/examples/example

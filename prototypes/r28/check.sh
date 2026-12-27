#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
sdk=harness
. ./scripts/check-sdk.sh
mkdir -p ../src/production
cp -R "$root/src/harnesswork" ../src/
cp -R "$root/src/production/handoff" "$root/src/production/handoff.rs" ../src/production/
echo 'pub mod harnesswork; pub mod production { pub mod handoff; }' >>../src/lib.rs
mkdir -p data
cp "$root/data/lab.json" data/
python3 -IB "$root/prototypes/r28/attach.py"
rustfmt --edition 2024 ../src/harness/runtime.rs ../src/harness/session/inputs/drive.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
d="$root/prototypes/r28"
mkdir -p demo
cp "$d/desk.rs" demo/
cp "$d/contract.rs" tests/record.rs
cp "$d/example.rs" examples/record.rs
rustfmt --edition 2024 --check tests/record.rs examples/record.rs
cargo clippy --frozen --test record --example record -- -D warnings
timeout 60 cargo test --frozen --test record
cargo build --frozen --example record
program=$CARGO_TARGET_DIR/debug/examples/record
for scenario in count lost closed follow result silent; do
    env -i "$program" "$scenario"
done
if env -i "$program" count >/dev/full 2>full; then exit 1;fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2>err; then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' err

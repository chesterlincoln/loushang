#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
d=$root/prototypes/r27
cp "$d/compaction.rs" ../src/harness/context/
echo 'pub mod compaction;' >>../src/harness/context.rs
cp "$d/contract.rs" tests/compact.rs
cp "$d/story.rs" examples/compact.rs
rustfmt --edition 2024 --check ../src/harness/context/compaction.rs tests/compact.rs examples/compact.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test compact --example compact -- -D warnings
timeout 50 cargo test --frozen --test compact
cargo build --frozen --example compact
demo=$(mktemp -d "$PWD/round.XXXXXX")
program=$CARGO_TARGET_DIR/debug/examples/compact
env -i "$program" save "$demo/history"
env -i "$program" read "$demo/history"
if env -i "$program" read "$demo/history" >/dev/full 2>full;then exit 1;fi
grep -F 'code: 28' full
echo 'use loushang::apphost;fn main(){}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>err;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' err

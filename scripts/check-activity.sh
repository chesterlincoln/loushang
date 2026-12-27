#!/bin/sh
set -eu
umask 077
sdk=harness
. ./scripts/check-sdk.sh
p="$root/scripts/tool-consumer"
mkdir -p ../src/production/transcript
cp "$root/src/production/transcript.rs" ../src/production/
echo 'pub mod production { pub mod transcript; }' >>../src/lib.rs
cp "$root/src/production/transcript/save.rs" ../src/production/transcript/
mkdir -p ../src/production/transcript/save
cp "$root/src/production/transcript/save/tests.rs" ../src/production/transcript/save/
cp "$p/recipient.rs" .
cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --manifest-path ../Cargo.toml --format-version 1 >/dev/null
cargo clippy --frozen --manifest-path ../Cargo.toml --lib -- -D warnings
cp "$p/tests/copy.rs" tests/
cp "$p/examples/save.rs" examples/
cargo clippy --frozen --test copy --example save -- -D warnings
cargo test --frozen --test copy
cargo build --frozen --example save
exe="$CARGO_TARGET_DIR/debug/examples/save"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
echo '已在临时目录保存 activity.jsonl，5 条活动，执行结果未知。' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" >/dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::production::coding; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2> fail; then exit 1; fi
grep -F 'unresolved import `loushang::production::coding`' fail

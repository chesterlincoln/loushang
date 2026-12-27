#!/bin/sh
set -eu
umask 077
sdk=harness
. ./scripts/check-sdk.sh
p="$root/prototypes/r24"
base=../src/harness/storage/discovery
mkdir -p "$base/retirement"
cp "$p/retention.rs" "$base/retirement/"
echo 'pub mod retention;' >> "$base/retirement.rs"
echo 'pub use retirement::retention;' >> "$base.rs"
echo 'pub use discovery::retention;' >> ../src/harness/storage.rs
echo 'pub use storage::retention;' >> ../src/harness/mod.rs
cp "$p/tests/retain.rs" tests/
cp "$p/examples/cleanup.rs" examples/
cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --manifest-path ../Cargo.toml --format-version 1 >/dev/null
cargo clippy --frozen --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test retain --example cleanup -- -D warnings
cargo test --frozen --test retain
cargo build --frozen --example cleanup
exe="$CARGO_TARGET_DIR/debug/examples/cleanup"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
printf '%s\n' '关闭后可重开，签收证据仍在使用。' '已核实原操作，日志与队列已清理。' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" >/dev/full 2>full;then exit 1;else test "$?" = 1;fi
grep -F 'code: 28' full
echo 'use loushang::production; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>fail;then exit 1; fi
grep -F 'unresolved import `loushang::production`' fail

#!/bin/sh
# 在 Rust 仓库根运行，隔离 K01 和消费方。
set -eu
umask 077
unset CDPATH
tmp=$(cd "${TMPDIR:-/tmp}" && pwd -P)
work=$(mktemp -d "$tmp/k04.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="$work/target" CARGO_BUILD_BUILD_DIR="$work/target"
mkdir -p "$work/sdk/src/harness" "$work/tests" "$work/examples" "$work/data/resources"
cp -R src/foundation "$work/sdk/src/"
cp -R src/harness/plugins src/harness/plugins.rs "$work/sdk/src/harness/"
cp Cargo.lock "$work/"
cp data/resources/review.bundle "$work/data/resources/"
cp tests/plugin_composition.rs "$work/tests/"
cp examples/plugin_composition.rs "$work/examples/"
cd "$work"
cat >sdk/Cargo.toml <<'TOML'
[package]
name="loushang"
version="0.1.0"
edition="2024"
[dependencies]
serde={version="1", features=["derive"]}
serde_json="1"
sha2="0.10"
rustix={version="1", features=["fs"]}
uuid={version="1", features=["v4"]}
TOML
cat >sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod foundation;
pub mod harness { pub mod plugins; }
RS
cat >Cargo.toml <<'TOML'
[package]
name="reader"
version="0.1.0"
edition="2024"
[dependencies]
loushang={path="sdk"}
TOML
cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu >/dev/null
cp Cargo.lock sdk/
cargo test -q --frozen --test plugin_composition -- --test-threads=1
cargo run -q --frozen --example plugin_composition >output
diff -u - output <<'OUT'
书目缺索引，补入后重试。
index v1
review v2
queries books.lookup
queries library.index
仅预检，未加载、未授权。
OUT
cat output
status=0
"$CARGO_TARGET_DIR/debug/examples/plugin_composition" >/dev/full 2>full || status=$?
test "$status" -eq 1
grep -F 'code: 28' full
cargo clippy -q --offline --manifest-path sdk/Cargo.toml --lib -- -D warnings
cargo clippy -q --frozen --tests --examples -- -D warnings
cargo fmt --check
rustfmt --edition 2024 --check sdk/src/harness/plugins.rs
printf 'use loushang::production; fn main() {}\n' > examples/forbidden.rs
status=0
cargo check --frozen --example forbidden 2>fail || status=$?
test "$status" -eq 101
grep -F 'unresolved import `loushang::production`' fail

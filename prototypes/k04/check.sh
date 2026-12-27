#!/bin/sh
# 在 Rust 仓库根运行，隔离 K01 和消费方。
set -eu
umask 077
proto=$(cd "$(dirname "$0")" && pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/k04.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="$work/target" CARGO_BUILD_BUILD_DIR="$work/target"
mkdir "$work/sdk" "$work/tests" "$work/examples"
git archive 6a50cc7e823fa8d65bbec239a673be6cfcbc3524 Cargo.lock data/resources/review.bundle src/foundation src/harness/plugins.rs src/harness/plugins | tar -x -C "$work/sdk"
cd "$work"
cp sdk/Cargo.lock .
mv sdk/data .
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
pub mod composition;
RS
cat >Cargo.toml <<'TOML'
[package]
name="reader"
version="0.1.0"
edition="2024"
[dependencies]
loushang={path="sdk"}
TOML
cp "$proto/composition.rs" sdk/src/
cp "$proto/contract.rs" tests/
cp "$proto/reading.rs" examples/
cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu >/dev/null
cargo test -q --frozen --test contract -- --test-threads=1
cargo run -q --frozen --example reading >output
diff -u - output <<'OUT'
书目缺索引，补入后重试。
index v1
review v2
queries books.lookup
queries library.index
仅预检，未加载、未授权。
OUT
cat output
cargo clippy -q --offline --manifest-path sdk/Cargo.toml --lib -- -D warnings
cargo clippy -q --frozen --tests --examples -- -D warnings
cargo fmt --check
rustfmt --edition 2024 --check sdk/src/composition.rs
printf 'use loushang::production; fn main() {}\n' > examples/forbidden.rs
status=0
cargo check --frozen --example forbidden 2>fail || status=$?
test "$status" -eq 101
grep -F 'unresolved import `loushang::production`' fail

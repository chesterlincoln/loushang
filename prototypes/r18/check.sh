#!/bin/sh
set -eu
umask 077
dir=$(mktemp -d "${TMPDIR:-/tmp}/r18.XXXXXXXX")
echo "$dir"
mkdir -p "$dir/sdk/src" "$dir/tests" "$dir/examples"
cp prototypes/r18/mock.rs "$dir/sdk/src/lib.rs"
cp prototypes/r18/contract.rs "$dir/tests/"
cp prototypes/r18/example.rs "$dir/examples/"
cd "$dir"
export CARGO_HOME="$dir/cache" CARGO_TARGET_DIR="$dir/target" CARGO_BUILD_BUILD_DIR="$dir/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=4
cat > sdk/Cargo.toml <<'SDK'
[package]
name = "r18"
version = "0.0.0"
edition = "2024"
SDK
cat > Cargo.toml <<'DOWNSTREAM'
[workspace]
[package]
name = "consumer"
version = "0.0.0"
edition = "2024"

[dependencies]
r18 = { path = "sdk" }
DOWNSTREAM
cargo tree --offline
cargo test --frozen --test contract
cargo clippy --frozen --manifest-path sdk/Cargo.toml -- -D warnings
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen --example example
env -i target/debug/examples/example > receipt
cat receipt
diff -u - receipt <<'EXPECTED'
east/a "月报"
记录损坏。
扫描不完整，核实后重新选择。
west/a "月报"
第 3 条记录 "补上日期"
第 1 条记录 "西区"
east/a "月报"
第 3 条记录 "补上日期"
第 1 条记录 "东区"
EXPECTED
if env -i target/debug/examples/example >/dev/full 2>full.log; then exit 1; else test "$?" = 1; fi
cat full.log
cp sdk/src/lib.rs original.rs
printf '\nuse crate::apphost;\n' >> sdk/src/lib.rs
if cargo check --frozen --manifest-path sdk/Cargo.toml 2>negative.log; then exit 1; fi
grep -F 'unresolved import `crate::apphost`' negative.log
cp original.rs sdk/src/lib.rs

#!/bin/sh
# 仅对固定提交的 Hosting 与本原型建立临时下游，保留路径供核对。
set -eu
umask 077
out=$(mktemp -d "${TMPDIR:-/tmp}/k34.XXXXXXXX")
echo "$out"
mkdir -p "$out/sdk" "$out/examples" "$out/tests"
git archive faac876aa940ca1c3e44a31d36aaf4a2080e6839 src/hosting Cargo.toml Cargo.lock > "$out/base.tar"
tar -xf "$out/base.tar" -C "$out/sdk"
cp "$out/sdk/Cargo.lock" "$out/"
mv "$out/sdk/Cargo.toml" "$out/base.toml"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' "$out/base.toml" > "$out/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["sync","macros"] }' >> "$out/sdk/Cargo.toml"
cat > "$out/Cargo.toml" <<'TOML'
[package]
name = "intro"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
TOML
cp prototypes/k34/contract.rs "$out/tests/"
cp prototypes/k34/start.rs "$out/examples/"
mkdir -p "$out/sdk/src/production/coding"
cp prototypes/k34/mock.rs "$out/sdk/src/production/coding/project.rs"
cd "$out"
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod hosting;
pub mod production { pub mod coding { pub mod project; } }
RS
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo test --offline --test contract
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen --example start
target/debug/examples/start > actual
diff -u - actual <<'EXPECTED'
为什么总额总是零？
src/total.rs 返回固定值 0。
只读分析。未运行检查，未发送内容。
EXPECTED
cat actual
if target/debug/examples/start >/dev/full; then exit 1; else test "$?" = 1; fi
echo 'use loushang::apphost; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; fi
grep 'error\[E0432\]: unresolved import `loushang::apphost`' rejection
mv examples/rejected.rs rejected.rs

#!/bin/sh
# 从仓库根目录运行。只在新建的临时副本中装入原型。
set -eu
trial=$(mktemp -d /tmp/loushang-r17.XXXXXXXX)
export CARGO_TARGET_DIR="$trial/target" CARGO_BUILD_BUILD_DIR="$trial/target"
mkdir "$trial/examples"
cp examples/private_state.rs "$trial/examples/"
echo "$trial"
mkdir -p "$trial/sdk/src" "$trial/src"
cp -R src/hosting "$trial/sdk/src/"
printf 'pub mod hosting;\n' > "$trial/sdk/src/lib.rs"
cp Cargo.lock "$trial/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' Cargo.toml > "$trial/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["sync","macros"] }' >> "$trial/sdk/Cargo.toml"
cat > "$trial/Cargo.toml" <<'TOML'
[package]
name = "r17"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
TOML
cp prototypes/r17/main.rs "$trial/src/"
source_dir=$(pwd)/prototypes/r17
cd "$trial"
if cargo check --offline > red.log 2>&1; then exit 1; fi
grep 'no method named .*workspace_files' red.log
cat "$source_dir/adapter.rs" >> sdk/src/hosting/workspace/roots.rs
cargo run --offline --quiet
cargo test --offline --quiet
cargo run --offline --quiet --example private_state
mkdir src/bin
printf 'use loushang::production;\nfn main() {}\n' > src/bin/rejected.rs
if cargo check --offline --bin rejected > negative.log 2>&1; then exit 1; fi
grep 'unresolved import .*loushang::production' negative.log

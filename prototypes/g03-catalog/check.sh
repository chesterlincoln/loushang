#!/bin/sh
# 从仓库根运行，TMPDIR 指向工程外独占的绝对目录，已按主锁缓存依赖。
set -eu
trial=$(mktemp -d "${TMPDIR:?}/catalog.XXXXXXXX")
echo "$trial"
export CARGO_TARGET_DIR="$trial/target" CARGO_BUILD_BUILD_DIR="$trial/target"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
base=fa3f9aeaeafa419a78eb6d9f1b61c87271d9b62e
mkdir -p "$trial"/sdk/src/apphost "$trial"/sdk/data "$trial"/examples
git archive "$base" Cargo.lock data/models.json data/lab.json src/ai/catalog.rs \
    src/ai/catalog/load.rs src/ai/catalog/layers.rs src/foundation \
    tests/catalog_choices.rs scripts/readiness/tests/matrix.txt > "$trial/inputs.tar"
tar -xf "$trial/inputs.tar" -C "$trial"
mv "$trial"/data/models.json "$trial"/sdk/data/
mv "$trial"/src/ai "$trial"/src/foundation "$trial"/sdk/src/
cp prototypes/g03-catalog/contract.rs "$trial/tests/"
cp prototypes/g03-catalog/example.rs "$trial/examples/"
cp prototypes/g03-catalog/measure.rs "$trial/sdk/src/foundation/json/"
cp prototypes/g03-catalog/catalog.rs "$trial/sdk/src/apphost/"
cd "$trial"
echo 'pub(crate) mod measure;' >> sdk/src/foundation/json/mod.rs
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod ai { mod catalog; pub use catalog::*; }
pub mod foundation;
pub mod apphost { pub mod catalog; }
RS
cat > sdk/Cargo.toml <<'TOML'
[package]
name = "loushang"
version = "0.1.0"
edition = "2024"
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
url = "2"
TOML
cat > Cargo.toml <<'TOML'
[package]
name = "consumer"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML
cargo tree --offline --depth 2
cargo test --frozen --test contract --test catalog_choices
cargo run --frozen --example example

#!/bin/sh
# 从仓库根运行。调用者提供工作区外独占的绝对目录及主锁对应的离线缓存。
set -eu
base=93b49e9a9a5d73a68fabf6ab0dffd7d4af2483af
trial=$(mktemp -d "${TMPDIR:?}/r02.XXXXXXXX")
echo "$trial"
git archive "$base" Cargo.lock data/lab.json data/models.json src/ai/catalog.rs \
    src/ai/catalog/layers.rs src/ai/catalog/load.rs src/foundation src/apphost/catalog.rs \
    src/apphost/catalog/measure.rs tests/catalog_composition.rs tests/host_catalog.rs > "$trial/base.tar"
tar -xf "$trial/base.tar" -C "$trial"
mkdir -p "$trial"/sdk/data "$trial"/examples
mv "$trial/src" "$trial/sdk/src"
mv "$trial/data/models.json" "$trial/sdk/data/"
cat > "$trial/sdk/Cargo.toml" <<'TOML'
[package]
name = "loushang"
version = "0.1.0"
edition = "2024"
[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
url = "2"
TOML
cat > "$trial/sdk/src/lib.rs" <<'RS'
#![forbid(unsafe_code)]
pub mod ai { mod catalog; pub use catalog::*; }
pub mod foundation;
pub mod apphost { pub mod catalog; }
RS
cat > "$trial/Cargo.toml" <<'TOML'
[package]
name = "consumer"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML

#!/bin/sh
# 在允许非特权用户命名空间的 Linux 主机，从工程根目录运行。先 cargo fetch --locked。
set -eu
echo 'f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247  data/models.json' | sha256sum --check
cargo fmt --all -- --check
cargo check --frozen --workspace --all-targets
cargo clippy --frozen --workspace --all-targets -- -D warnings
cargo test --frozen --workspace
for path in examples/*.rs; do
    name=$(basename "$path" .rs)
    cargo run --frozen -p loushang --example "$name"
done
node prototypes/surface/test.mjs
node prototypes/surface/example.mjs
cargo clippy --frozen --features desktop --bin loushang -- -D warnings
cargo build --frozen --features desktop --bin loushang

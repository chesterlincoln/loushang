#!/bin/sh
# 仅在独立副本上换装原型。每次独占新目录。
set -eu
src=prototypes/r02
trial=$(sh "$src/prepare.sh")
echo "$trial"
sdk="$trial/sdk/src"
sed -i '/^impl CatalogLayers/,$d' "$sdk/ai/catalog/layers.rs"
cat "$src/layers.rs" >> "$sdk/ai/catalog/layers.rs"
sed -i '/^pub use layers::/a pub use layers::{Declaration, LayerError, LayeredCatalog};' "$sdk/ai/catalog.rs"
# 将 G03 的错误映射原样提成私有函数，同时供严格追加和分层载入使用。
sed -i '/^    current.with_json(input)/,/^    })$/ {
s/^    current.with_json(input).*/    current.with_json(input).map_err(reject)\n}\n\nfn reject(err: CatalogError) -> Rejection {\n    match err {/
s/^    })$/    }/
}' "$sdk/apphost/catalog.rs"
cat "$src/reload.rs" >> "$sdk/apphost/catalog.rs"
cp "$src/contract.rs" "$trial/tests/"
cp "$src/example.rs" "$trial/examples/"
cd "$trial"
export CARGO_TARGET_DIR="$trial/target" CARGO_BUILD_BUILD_DIR="$trial/target"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
cargo tree --offline --depth 2
cargo test --frozen --test contract --test catalog_composition --test host_catalog
cargo build --frozen --example example
mkdir run
cd run
env -i ../target/debug/examples/example > receipt
cat receipt
if env -i ../target/debug/examples/example > /dev/full 2> full.log; then exit 1; else test "$?" = 1; fi
cat full.log
diff -u - receipt <<'EXPECTED'
载入后使用 https://project.example.org/v1，来源顺序 项目层[0] 用户层[0] 内置目录
项目层[1]，目录格式错误（行 2，字节列 11），保留上次目录
更新后使用 https://project.example.org/v1，来源顺序 项目层[0] 用户层[0] 内置目录
移除项目配置后使用 https://inference.example.org/v1，来源顺序 用户层[0] 内置目录
移除用户配置后使用 https://api.deepseek.com，来源顺序 内置目录
EXPECTED

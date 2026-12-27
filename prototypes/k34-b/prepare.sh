#!/bin/sh
# 仓库根执行。仅在指定的新目录导出基线与应用设计原型。
set -eu
umask 077
out=${1:?请指定新目录}
mkdir "$out"
src=prototypes/k34-b
mkdir "$out/sdk" "$out/tests" "$out/examples" "$out/data"
git archive 848ef8c06b4ed590725520fa588ee597bfdd96ee Cargo.toml Cargo.lock src/agent src/ai src/foundation src/harness src/hosting src/production/coding.rs src/production/coding data/models.json data/lab.json data/route.json tests/plugin_host.rs tests/coding.rs data/inspect.json > "$out/base.tar"
tar -xf "$out/base.tar" -C "$out/sdk"
cp "$src"/Cargo.toml "$src"/local.rs "$out/"
cp "$src"/tests/contract.rs "$out/tests/"
mv "$out/sdk/tests/plugin_host.rs" "$out/sdk/tests/coding.rs" "$out/tests/"
mv "$out/sdk/data/inspect.json" "$out/data/"
cp "$src"/examples/task.rs "$out/examples/"
cp "$out/sdk/Cargo.lock" "$out/"
cp "$src"/files.rs "$out/sdk/src/production/coding/"
patch -d "$out/sdk" --fuzz=0 -p1 < "$src"/coding.patch
cd "$out"
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod agent;
pub mod ai;
pub mod foundation;
pub mod harness;
pub mod hosting;
pub mod production {
    pub mod coding;
}
RS
sed -i -E '/^\[features\]/,$d; /^(hyper|hyper-util|http-body-util|crossterm|unicode-width|clap) =/d; /^tokio =/c\tokio = { version = "1", features = ["rt","macros","sync","time"] }' sdk/Cargo.toml
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
cargo tree --offline -e normal > dependencies
python3 - <<'PY'
import pathlib, tomllib
def packages(path):
    return {(p["name"],p["version"],p.get("source"),p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
if packages("Cargo.lock") - packages("sdk/Cargo.lock") != {("file-client","0.1.0",None,None)}:
    raise SystemExit("依赖偏离主锁")
PY

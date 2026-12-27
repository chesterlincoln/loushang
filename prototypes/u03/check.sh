#!/bin/sh
# 从仓库根运行。独立的本地入口只依赖 Hosting，另在产品汇合时查完整装配。
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/visit.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src/production/coding" "$out/examples" "$out/tests"
cp -R src/hosting "$out/sdk/src/"
cp src/production/coding/project.rs "$out/sdk/src/production/coding/"
cp prototypes/u03/registration.rs "$out/sdk/src/local.rs"
cp prototypes/u03/tests/visits.rs "$out/tests/"
cp prototypes/u03/examples/enter.rs "$out/examples/"
cp Cargo.lock "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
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
cd "$out"
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod hosting;
pub mod local;
pub mod production { pub mod coding { pub mod project; } }
RS
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("intro","0.0.0",None,None)}:
    sys.exit("独立依赖偏离主锁")
print("主锁子集与本地消费者共", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --test visits > result || { cat result; exit 1; }
cat result
grep -q '^test result: ok\. 6 passed; 0 failed; 0 ignored;' result
cargo build --frozen --example enter
target/debug/examples/enter > actual
diff -u - actual <<'EXPECTED'
src/sum.rs 第 2 行固定返回 0。
原项目已重开并关闭。仅本地读取。
EXPECTED
cat actual
if target/debug/examples/enter >/dev/full 2> write-error; then exit 1; else test "$?" = 1; fi
grep -q 'code: 28' write-error
echo 'use loushang::apphost; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; else test "$?" = 101; fi
grep -q 'error\[E0432\]: unresolved import `loushang::apphost`' rejection
echo '已核实输出写满和误引 AppHost 均失败。'

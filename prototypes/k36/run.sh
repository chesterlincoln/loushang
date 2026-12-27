#!/bin/sh
# 固定基线的仓库根目录。只在新目录中给 SDK 增加一个原型模块。
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/study.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src/production" "$out/sdk/data" "$out/tests" "$out/examples" "$out/run"
cp -R src/agent src/ai src/foundation src/harness src/hosting "$out/sdk/src/"
cp -R src/production/coding src/production/coding.rs "$out/sdk/src/production/"
cp data/models.json data/lab.json data/route.json "$out/sdk/data/"
cp Cargo.lock "$out/"
cp -R prototypes/k36/examples prototypes/k36/tests "$out/"
cp prototypes/k36/study.rs "$out/sdk/src/production/coding/"
echo "pub mod study;" >> "$out/sdk/src/production/coding.rs"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(serde|serde_json|url|async-trait|jsonschema|tokio-util|getrandom|uuid|base64|reqwest|sha2|sha1|flate2|similar|tempfile|rustix) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["rt","macros","sync","time"] }' >> "$out/sdk/Cargo.toml"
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
cat > Cargo.toml <<'TOML'
[package]
name = "line-client"
version = "0.1.0"
edition = "2024"

[dependencies]
loushang = { path = "sdk" }
async-trait = "0.1"
serde_json = "1"
tempfile = "3"
tokio = { version = "1", features = ["rt", "macros"] }
TOML
case "${CARGO_TARGET_DIR:-}" in
    /*) ;;
    *) export CARGO_TARGET_DIR="$out/target";;
esac
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("line-client", "0.1.0", None, None)}:
    sys.exit("依赖偏离主锁")
print("独立工程", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo fmt --all -- --check
cargo clippy --frozen -p loushang --lib -- -D warnings
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --test reading > result || { cat result; exit 1; }
cat result
grep -q '^test result: ok\. 10 passed; 0 failed; 0 ignored;' result
cargo build --frozen --example locate
exe="$CARGO_TARGET_DIR/debug/examples/locate"
env -i TMPDIR="$out/run" "$exe" > actual
diff -u - actual <<'EXPECTED'
bill.rs 第 2–3 行传入 unit。
unit.rs 的 base 返回 0。
EXPECTED
cat actual
if env -i TMPDIR="$out/run" "$exe" --decline > declined 2> rejection; then exit 1; else test "$?" = 1; fi
test ! -s declined
grep -F "未发布，请核对披露许可" rejection
if env -i TMPDIR="$out/run" "$exe" >/dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
test -z "$(ls -A run)"
echo 'use loushang::apphost; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; else test "$?" = 101; fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' rejection

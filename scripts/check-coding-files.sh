#!/bin/sh
# 在仓库根运行。可指定独立的绝对路径 CARGO_TARGET_DIR 复用同一工具链缓存。
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/coding-files.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src/production" "$out/sdk/data" "$out/tests" "$out/examples" "$out/run"
cp -R src/agent src/ai src/foundation src/harness src/hosting "$out/sdk/src/"
cp -R src/production/coding src/production/coding.rs "$out/sdk/src/production/"
cp data/models.json data/lab.json data/route.json "$out/sdk/data/"
cp -R tests/coding_files tests/coding_files.rs tests/plugin_host.rs "$out/tests/"
cp -R examples/file_task examples/file_task.rs "$out/examples/"
cp Cargo.lock "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(serde|serde_json|url|async-trait|jsonschema|tokio-util|getrandom|uuid|base64|reqwest|sha2|sha1|flate2|similar|tempfile|nix|rustix) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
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
name = "file-client"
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
if current - packages(sys.argv[1]) != {("file-client", "0.1.0", None, None)}:
    sys.exit("依赖偏离主锁")
print("独立工程", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo fmt --all -- --check
cargo clippy --frozen -p loushang --lib -- -D warnings
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --test coding_files > result || { cat result; exit 1; }
cat result
grep -q '^test result: ok\. 17 passed; 0 failed; 0 ignored;' result
cargo test --frozen --test plugin_host -- actual_coding_tools_fit_128 dependency_order_and_coding_signature_order manual_tool_signatures > legacy || { cat legacy; exit 1; }
cat legacy
grep -q '^test result: ok\. 3 passed; 0 failed; 0 ignored;' legacy
cargo build --frozen --example file_task
exe="$CARGO_TARGET_DIR/debug/examples/file_task"
env -i TMPDIR="$out/run" "$exe" > actual
diff -u - actual <<'EXPECTED'
sum.rs 返回固定值 0。
本地只读分析，未运行检查。
EXPECTED
cat actual
if env -i TMPDIR="$out/run" "$exe" >/dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
test -z "$(ls -A run)"
echo 'use loushang::apphost; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; else test "$?" = 101; fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' rejection

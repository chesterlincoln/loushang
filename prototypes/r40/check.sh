#!/bin/sh
# 私有隔离 SDK，Fake 不启动程序。真实命令另验。
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/proof.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src"
git archive 88a5765043dce982cb123d93671cd5beca17cada src/hosting Cargo.toml Cargo.lock |tar x -C "$out/sdk"
mv "$out/sdk/Cargo.lock" "$out/"
cp -R prototypes/r40/tests prototypes/r40/examples "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|getrandom|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' "$out/sdk/Cargo.toml" > "$out/trimmed"
echo 'tokio = { version = "1", features = ["rt","sync","macros","time"] }' >>"$out/trimmed"
mv "$out/trimmed" "$out/sdk/Cargo.toml"
printf '%s\n' '#![forbid(unsafe_code)]' 'pub mod hosting;' >"$out/sdk/src/lib.rs"
cat > "$out/Cargo.toml" <<'TOML'
[workspace]
members = ["sdk"]
default-members = ["."]

[package]
name = "proof"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
tokio = { version = "1", features = ["rt","time","macros"] }
TOML
python3 prototypes/r40/attach.py "$out/sdk/src/hosting"
cd "$out"
export CARGO_TARGET_DIR="$root/target/loushang-r40" CARGO_BUILD_BUILD_DIR="$root/target/loushang-r40"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("proof","0.0.0",None,None)}:
    sys.exit("独立依赖偏离主锁")
print("主锁子集与本地消费者共", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo clippy --frozen --all-targets -- -D warnings
cargo clippy --frozen -p loushang --lib -- -D warnings
cargo test --frozen --tests --no-run
timeout 40s cargo test --frozen --tests
cargo build --frozen --example command_start
"$CARGO_TARGET_DIR/debug/examples/command_start"
echo 'use loushang::harness; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; else test "$?" = 101; fi
grep -q 'error\[E0432\]: unresolved import `loushang::harness`' rejection
echo '误引 loushang::harness 被拒绝 (E0432)'

#!/bin/sh
# 独立的本机启动原型，使用受信的私有临时目录。
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/browse.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src/production/coding" "$out/src"
cp -R src/hosting "$out/sdk/src/"
cp src/production/coding/project.rs "$out/sdk/src/production/coding/"
cp src/local.rs "$out/sdk/src/"
cp prototypes/browse/*.rs "$out/src/"
cp Cargo.lock "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|getrandom|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["sync","macros"] }' >> "$out/sdk/Cargo.toml"
cat > "$out/sdk/src/lib.rs" <<'RS'
#![forbid(unsafe_code)]
pub mod hosting;
pub mod local;
pub mod production { pub mod coding { pub mod project; } }
RS
cat > "$out/Cargo.toml" <<'TOML'
[package]
name = "shelf"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML
grep '^clap =' Cargo.toml >> "$out/Cargo.toml"
cd "$out"
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("shelf","0.0.0",None,None)}:
    sys.exit("独立依赖偏离主锁")
print("主锁子集与本地消费者共", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen
python3 "$root/prototypes/browse/visit.py" "$PWD/target/debug/shelf"

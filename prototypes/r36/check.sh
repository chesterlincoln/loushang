#!/bin/sh
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/save.XXXXXXXX")
echo "$out"
mkdir -p "$out/sdk/src"
cp -R src/hosting "$out/sdk/src/"
cp Cargo.toml "$out/sdk/"
cp Cargo.lock "$out/"
mkdir "$out/tests" "$out/examples"
cp prototypes/r36/save.rs "$out/examples/"

sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|getrandom|uuid|similar|flate2|nix|rustix|tempfile|tokio-util) =/p' "$out/sdk/Cargo.toml" > "$out/trimmed"
echo 'tokio = { version = "1", features = ["rt","sync","macros","time"] }' >>"$out/trimmed"
mv "$out/trimmed" "$out/sdk/Cargo.toml"
printf '%s\n' '#![forbid(unsafe_code)]' 'pub mod hosting;' >"$out/sdk/src/lib.rs"
cat > "$out/Cargo.toml" <<'TOML'
[workspace]
members = ["sdk"]
default-members = ["."]

[package]
name = "saver"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
tokio = { version = "1", features = ["rt","time","macros"] }
TOML
cd "$out"
export CARGO_TARGET_DIR="$out/target"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("saver","0.0.0",None,None)}:
    sys.exit("独立依赖偏离主锁")
print("主锁子集与本地消费者共", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
d="$root/prototypes/r36"
cp "$d/contract.rs" tests/save.rs
cp "$d/race.rs" sdk/src/hosting/workspace/r36.rs
echo '#[path="r36.rs"] mod r36;' >>sdk/src/hosting/workspace/read_faults.rs
python3 -IB "$d/attach.py"
rustfmt --edition 2024 sdk/src/hosting/workspace/write.rs
cargo test --frozen -p loushang --lib r36:: -- --nocapture
cargo clippy --frozen -p loushang --lib -- -D warnings
cargo clippy --frozen --example save --test save -- -D warnings
cargo test --frozen --test save
cargo build --frozen --example save
exe="$CARGO_TARGET_DIR/debug/examples/save"
env -i "$exe" >single
env -i "$exe" unit >shared
cmp single shared
cat single
grep -q '数量 12' single
if env -i "$exe" >/dev/full 2>error;then exit 1;fi
grep -F 'code: 28' error
echo 'use loushang::harness;' >tests/wrong.rs
if cargo check --frozen --test wrong 2>wrong;then exit 1;fi
grep -F 'unresolved import `loushang::harness`' wrong

#!/bin/sh
set -eu
umask 077
root=$(pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/save.XXXXXXXX")
out=$(cd "$out" && pwd -P)
echo "$out"
mkdir -p "$out/sdk/src"
cp -R src/hosting "$out/sdk/src/"
cp Cargo.toml "$out/sdk/"
cp Cargo.lock "$out/"
mkdir "$out/tests" "$out/examples"
cp tests/save.rs "$out/tests/"
cp examples/save.rs "$out/examples/"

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
sha2 = "0.10"
tempfile = "3"
tokio = { version = "1", features = ["rt","time","macros"] }
TOML
cd "$out"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$out/target}"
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
cargo clippy --frozen -p loushang --lib --tests -- -D warnings
cargo clippy --frozen --example save --test save -- -D warnings
cargo test --frozen -p loushang --lib --no-run
timeout 45s cargo test --frozen -p loushang --lib -- --nocapture \
  read_faults::save:: workspace::tests::process_boundaries \
  process_exit_can_leave failed_partial_acquisition \
  publication_and_revocation_have_a_single_order \
  cancellation_after_lock_and_failed_parent_sync
cargo test --frozen --test save -- --nocapture
cargo build --frozen --example save
exe="$CARGO_TARGET_DIR/debug/examples/save"
env -i "$exe" >single
env -i "$exe" unit >shared
cmp single shared
cat single
grep -xq '保存时发现冲突，原提案失效' single
grep -xq '当前数量 12' single
grep -xq '请重新核对并申请批准' single
if env -i "$exe" >/dev/full 2>error; then exit 1; fi
grep -F 'code: 28' error
echo 'use loushang::harness;' >tests/wrong.rs
if cargo check --frozen --test wrong 2>wrong; then exit 1; else test "$?" = 101; fi
grep -F 'unresolved import `loushang::harness`' wrong
mv tests/wrong.rs rejected.rs

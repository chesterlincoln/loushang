#!/bin/sh
set -eu
umask 077
root=$(pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/author.XXXXXXXX")
echo "$work"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
# 下游、SDK 与目标目录成组隔离，避免同名旧库进入本轮。
export CARGO_TARGET_DIR="$work/target"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
mkdir -p "$work/sdk/src/harness" "$work/tests" "$work/examples"
cp -R src/foundation "$work/sdk/src/"
cp -R src/harness/plugins src/harness/plugins.rs "$work/sdk/src/harness/"
cat > "$work/sdk/src/lib.rs" <<'RS'
#![forbid(unsafe_code)]
pub mod foundation;
pub mod harness { pub mod plugins; }
RS
awk '/^\[features\]/ { exit } /^\[dependencies\]/ {print; next} /^(name|version|edition|publish|serde|serde_json|sha2|uuid|rustix) =/ || /^\[package\]/' Cargo.toml | sed 's/"fs","process","event"/"fs"/' > "$work/sdk/Cargo.toml"
cat > "$work/Cargo.toml" <<'TOML'
[package]
name = "writer"
version = "0.1.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML
cp Cargo.lock "$work/"
mkdir -p "$work/data/resources"
cp data/resources/review.bundle "$work/data/resources/"
cp tests/plugin_pack.rs tests/plugin_verify.rs "$work/tests/"
cp examples/plugin_pack.rs examples/plugin_verify.rs "$work/examples/"
cd "$work"
cargo metadata --offline --format-version 1 --filter-platform x86_64-unknown-linux-gnu >/dev/null
python3 - "$root/Cargo.lock" <<'PYLOCK'
import sys, tomllib
def entries(path):
    with open(path, "rb") as f:
        return {(p['name'],p['version'],p['source'],p['checksum']) for p in tomllib.load(f)['package'] if 'source' in p}
actual=entries("Cargo.lock")
if not actual or actual - entries(sys.argv[1]):
    raise SystemExit("锁文件不匹配")
print("匹配主锁", len(actual))
PYLOCK
cp Cargo.lock sdk/
pack=$CARGO_TARGET_DIR/debug/examples/plugin_pack
verify=$CARGO_TARGET_DIR/debug/examples/plugin_verify
for mode in primary alternate; do
    if [ "$mode" = alternate ]; then
        sed -i 's/^serde_json = "1"$/serde_json = {version="1", features=["arbitrary_precision"]}/' sdk/Cargo.toml
        grep -F 'features=["arbitrary_precision"]' sdk/Cargo.toml
    fi
    cargo clippy --offline --manifest-path sdk/Cargo.toml --lib -- -D warnings
    cargo clippy --frozen --tests --examples -- -D warnings
    cargo test --frozen --tests
    cargo build --frozen --examples
    env -i "$pack" > "$mode.bundle" 2> "$mode.pin"
    cmp data/resources/review.bundle "$mode.bundle"
    hash=$(sha256sum "$mode.bundle" | cut -d' ' -f1)
    grep -Fx "静态检查通过，未装载、未授权。review v2 $hash" "$mode.pin"
    # 收件方只读本次来件，预期来自独立编入的核对记录。
    env -i "$verify" < "$mode.bundle" > "$mode.out"
    diff -u - "$mode.out" <<'OUT'
review v2 与预期原件相符。
能力 1 项，资源 1 项。
未装载，未授权。
OUT
    cat "$mode.out"
done
status=0
env -i "$pack" >/dev/full 2>full || status=$?
test "$status" -eq 1
grep -F 'code: 28' full
status=0
env -i "$pack" >incomplete.bundle 2>/dev/full || status=$?
test "$status" -eq 1
printf 'use loushang::production; fn main() {}\n' > examples/forbidden.rs
status=0
cargo check --frozen --example forbidden 2>fail || status=$?
test "$status" -eq 101
grep -F 'unresolved import `loushang::production`' fail

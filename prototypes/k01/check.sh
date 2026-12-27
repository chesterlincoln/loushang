#!/bin/sh
set -eu
umask 077
root=$(pwd -P)
d=$root/prototypes/k01
work=$(mktemp -d "${TMPDIR:-/tmp}/k01.XXXXXXXX")
echo "$work"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
# 原型与正式库的包名和版本相同，不能共用旧的构建缓存。
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$root/target/loushang-k01"}/prototype
export CARGO_BUILD_BUILD_DIR=$CARGO_TARGET_DIR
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
mkdir -p "$work/sdk/src/harness/plugins/author"
cp "$d/author.rs" "$work/sdk/src/harness/plugins/"
cp "$d/check.rs" "$work/sdk/src/harness/plugins/author/"
grep -Fxq 'pub mod author;' "$work/sdk/src/harness/plugins.rs" || echo 'pub mod author;' >> "$work/sdk/src/harness/plugins.rs"
cp "$d/contract.rs" "$work/tests/"
cp "$d/example.rs" "$work/examples/build.rs"
rustfmt --edition 2024 --check "$work/sdk/src/harness/plugins/author.rs" "$work/tests/contract.rs" "$work/examples/build.rs"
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
check() {
    cargo clippy --frozen --no-deps --test contract --example build -- -D warnings
    cargo test --frozen --test contract
    cargo build --frozen --example build
    env -i "$CARGO_TARGET_DIR/debug/examples/build" > "$1.bundle" 2>"$1.pin"
    hash=$(sha256sum "$1.bundle" | cut -d' ' -f1)
    grep -Fx "静态检查通过，未装载、未授权。review v2 $hash" "$1.pin"
}
cp Cargo.lock sdk/
cargo clippy --offline --manifest-path sdk/Cargo.toml --lib -- -D warnings
check primary
sed -i 's/^serde_json = "1"$/serde_json = {version="1", features=["arbitrary_precision"]}/' sdk/Cargo.toml
grep -F 'features=["arbitrary_precision"]' sdk/Cargo.toml
check alternate
cmp primary.bundle alternate.bundle
status=0
env -i "$CARGO_TARGET_DIR/debug/examples/build" >/dev/full 2>full || status=$?
test "$status" -eq 1
grep -F 'code: 28' full
printf 'use loushang::production; fn main() {}\n' > examples/forbidden.rs
status=0
cargo check --frozen --example forbidden 2>fail || status=$?
test "$status" -eq 101
grep -F 'unresolved import `loushang::production`' fail

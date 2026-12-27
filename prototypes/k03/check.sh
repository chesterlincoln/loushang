#!/bin/sh
set -eu
umask 077
unset K03_FIXTURE_EXIT K03_TEST_ROOT K03_CONFLICT_ROOT K03_ALTERED
root=$(pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/install.XXXXXXXX")
echo "$work"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
export CARGO_TARGET_DIR="$work/target"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
mkdir -p "$work/sdk/src/harness" "$work/tests" "$work/examples" "$work/data/resources"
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
name = "manager"
version = "0.1.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML
cp Cargo.lock "$work/"
cp data/resources/review.bundle "$work/data/resources/"
cp prototypes/k03/contract.rs "$work/tests/"
cp prototypes/k03/example.rs "$work/examples/"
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
plugins=sdk/src/harness/plugins
mkdir "$plugins/local"
cp "$root/prototypes/k03/local.rs" "$plugins/"
cp "$root/prototypes/k03/fixture.rs" "$plugins/local/"
echo 'pub mod local;' >> "$plugins.rs"
cargo clippy --frozen --manifest-path sdk/Cargo.toml --lib -- -D warnings
cargo clippy --frozen --tests --examples -- -D warnings
cargo test --frozen --tests
cargo build --frozen --example example
mkdir desk interrupted
example="$CARGO_TARGET_DIR/debug/examples/example"
env -i "$example" "$work/desk" > normal.log
grep -F 'deliver-7 安装已提交，清单 1' normal.log
grep -F 'review v2 已复核' normal.log
grep -F '未加载，未授权' normal.log
if env -i K03_FIXTURE_EXIT=committed "$example" "$work/interrupted" > lost.log; then exit 1; else test "$?" = 86; fi
test ! -s lost.log
env -i "$example" "$work/interrupted" --check > checked.log
cmp normal.log checked.log
echo 'use loushang::production;' > tests/forbidden.rs
if cargo check --frozen --test forbidden > forbidden.log 2>&1; then exit 1; else test "$?" = 101; fi
grep -F 'error[E0432]' forbidden.log
grep -F 'loushang::production' forbidden.log
mv tests/forbidden.rs forbidden.rs

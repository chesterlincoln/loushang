#!/bin/sh
# 在仓库根执行，只使用给定的提交树和本目录中的独立调用方。
set -eu
base=896d6fc30e7f6894257937132ee478bf2a7aa856
work=$(mktemp -d "${TMPDIR:?}/tools.XXXXXXXX")
echo "$work"
mkdir "$work/sdk" "$work/run"
git archive "$base" Cargo.toml Cargo.lock src/ai src/agent src/foundation src/harness data/models.json > "$work/sdk.tar"
tar -xf "$work/sdk.tar" -C "$work/sdk"
cp prototypes/g02-tools/mock.rs prototypes/g02-tools/example.rs prototypes/g02-tools/contracts.rs "$work/"
cd "$work"
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never TMPDIR="$PWD/run"
cp sdk/Cargo.lock .
mv sdk/Cargo.toml full.toml
sed -E '/^\[features\]/,$d; /^(hyper|hyper-util|http-body-util|crossterm|unicode-width|clap|similar|sha1|flate2) =/d; s/"fs","process","event"/"fs","process"/; s/"rt-multi-thread".*\]/"rt", "sync", "time"]/' full.toml > sdk/Cargo.toml
printf '#![forbid(unsafe_code)]\npub mod ai;\npub mod agent;\npub mod foundation;\npub mod harness;\n' > sdk/src/lib.rs
cat > Cargo.toml <<'TOML'
[package]
name = "consumer"
version = "0.0.0"
edition = "2024"
[lib]
path = "mock.rs"
[[test]]
name = "contracts"
path = "contracts.rs"
[[example]]
name = "tools"
path = "example.rs"
[[example]]
name = "forbidden"
path = "forbidden.rs"
[dependencies]
loushang = { path = "sdk" }
async-trait = "0.1"
serde_json = "1"
tempfile = "3"
tokio = { version = "1", features = ["rt", "macros"] }
TOML
printf "use loushang::production;\nuse loushang::apphost;\nfn main() {}\n" > forbidden.rs
cargo tree --offline -e features > features.log
cargo test --frozen --test contracts > test.log
cat test.log
grep -q '^test result: ok. 3 passed; 0 failed; 0 ignored;' test.log
cargo build --frozen --example tools
exe="$CARGO_TARGET_DIR/debug/examples/tools"
(cd run && env -i TMPDIR="$PWD" "$exe") > receipt
cat receipt
diff -u - receipt <<'EXPECTED'
archive 用户拒绝了本次操作，实际计数 0
archive 已计数，实际计数 1
bookmark 用户拒绝了本次操作，实际计数 0
bookmark 已计数，实际计数 1
EXPECTED
if (cd run && env -i TMPDIR="$PWD" "$exe") > /dev/full 2> full.log; then exit 1; else test "$?" = 1; fi
grep -F "code: 28" full.log
library=$(find target -name 'libloushang-*.rlib' -type f)
tests=$(find target -name 'contracts-*' -type f -executable)
find sdk/src sdk/data -type f | sort | xargs sha256sum > sources.sha256
sha256sum Cargo.toml Cargo.lock sdk/Cargo.toml sources.sha256 *.rs "$library" "$tests" "$exe" test.log receipt full.log
if cargo build --frozen --example forbidden 2> forbidden.log; then exit 1; else test "$?" = 101; fi
grep -Fx 'error[E0432]: unresolved import `loushang::production`' forbidden.log
grep -Fx 'error[E0432]: unresolved import `loushang::apphost`' forbidden.log

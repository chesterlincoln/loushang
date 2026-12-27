#!/bin/sh
# 只在独立目录中接入 R31 夹具和 G02 正式消费工程。
set -eu
base=fd29cf54b14944c91fb1d688784a5f397c975685
lab=$(mktemp -d "${TMPDIR:?}/bridge.XXXXXXXX")
echo "$lab"
mkdir "$lab/frozen"
git archive "$base" Cargo.toml Cargo.lock src/ai src/agent src/harness src/foundation data scripts/tool-consumer scripts/check-sdk.sh > "$lab/base.tar"
tar -xf "$lab/base.tar" -C "$lab/frozen"
cp prototypes/r31/tools.rs prototypes/r31/live.rs prototypes/r31/driver.rs "$lab/"
cd "$lab/frozen"
export TMPDIR="$lab" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
sdk=harness
. ./scripts/check-sdk.sh
cp "$lab/tools.rs" "$lab/live.rs" ../src/harness/
printf '\npub mod tools;\npub mod live;\n' >> ../src/harness/mod.rs
cp "$lab/driver.rs" tests/driver.rs
if cargo test --frozen --test driver > driver.log; then :; else cat driver.log; exit 1; fi
cat driver.log
grep -q '^test result: ok. 3 passed; 0 failed; 0 ignored;' driver.log
sha256sum Cargo.lock ../src/harness/tools.rs ../src/harness/live.rs tests/driver.rs "$(find target -name 'libloushang-*.rlib')" "$(find target -type f -name 'driver-*' -executable)"

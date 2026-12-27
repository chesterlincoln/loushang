#!/bin/sh
# 复用通过 R07 的独立下游工程。相同的包锁、数据和源码。
set -eu
git diff --exit-code b707ab453 453ba75ec -- src/ai Cargo.toml Cargo.lock data
d=$(sh prototypes/r07/prepare.sh)
echo "$d"
cp prototypes/r08/contract.rs "$d/tests/charges.rs"
cp prototypes/r08/example.rs "$d/examples/charges.rs"
cd "$d"
export CARGO_TARGET_DIR="${R08_TARGET:-$PWD/target}" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
cargo build --offline -p loushang --lib
cargo clippy --frozen --test charges --example charges -- -D warnings
cargo test --frozen --test charges
cargo build --frozen --example charges
exe="$CARGO_TARGET_DIR/debug/examples/charges"
"$exe" >receipt
cat receipt
grep -Fx '模拟请求，共尝试 2 次。' receipt >/dev/null
grep -Fx '本次回复共 115 token。' receipt >/dev/null
grep -E '^回复估价 0\.[0-9]+ USD$' receipt >/dev/null
grep -Fx '首次尝试费用未知，请核对账单。' receipt >/dev/null
if "$exe" >/dev/full;then exit 1;else test "$?" = 1;fi
sha256sum tests/charges.rs examples/charges.rs Cargo.lock "$exe"

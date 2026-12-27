#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/prototypes/r34/audit.rs" src/lib.rs
cp "$root/prototypes/r34/contract.rs" tests/audit.rs
cp "$root/prototypes/r34/report.rs" examples/report.rs
rustfmt --edition 2024 --check src/lib.rs tests/audit.rs examples/report.rs
cargo clippy --frozen --test audit --example report -- -D warnings
timeout 90 cargo test --frozen --test audit
cargo build --frozen --example report
env -i "$CARGO_TARGET_DIR/debug/examples/report" >actual
printf '%s\n' '执行已结束，清理待核实。' '归档方已确认成功和清理，会话尚未登记结果。' |cmp - actual
cat actual
echo 'use loushang::apphost; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>rejected;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' rejected

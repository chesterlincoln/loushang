#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/tests/execution_audit.rs" tests/
cp "$root/examples/execution_audit.rs" examples/
rustfmt --edition 2024 --check tests/execution_audit.rs examples/execution_audit.rs
cargo clippy --frozen --test execution_audit --example execution_audit -- -D warnings
timeout 90 cargo test --frozen --test execution_audit
cargo build --frozen --example execution_audit
env -i "$CARGO_TARGET_DIR/debug/examples/execution_audit" >actual
printf '%s\n' '执行已结束，清理待核实。' '归档方已确认成功和清理，会话尚未登记结果。' |cmp - actual
cat actual
if env -i "$CARGO_TARGET_DIR/debug/examples/execution_audit" >/dev/full;then exit 1;fi
echo 'use loushang::apphost; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>rejected;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' rejected

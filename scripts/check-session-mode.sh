#!/bin/sh
set -eu
umask 077
unset LOUSHANG_SESSION_CASE LOUSHANG_SESSION_FAULT
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/tests/session_mode.rs" tests/
cp "$root/examples/session_mode.rs" examples/
cargo metadata --offline --manifest-path ../Cargo.toml --format-version 1 --filter-platform x86_64-unknown-linux-gnu >/dev/null
cargo clippy --frozen --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test session_mode --example session_mode -- -D warnings
cargo test --frozen --test session_mode -- --include-ignored --nocapture --test-threads=1
cargo build --frozen --example session_mode
program="$CARGO_TARGET_DIR/debug/examples/session_mode"
mkdir session-one session-two session-full
(umask 0477; env -i "$program" "$PWD/session-one") >session-receipt
(umask 0277; env -i "$program" "$PWD/session-two") >session-other
cmp session-receipt session-other
grep -F '核对命名操作 order' session-receipt
if env -i "$program" "$PWD/session-one" 2>session-error; then exit 1; else test "$?" = 1; fi
grep -F '已有会话' session-error
if env -i "$program" "$PWD/session-full" >/dev/full 2>session-error; then exit 1; else test "$?" = 1; fi
grep -F '命名操作 order 已核实，回执输出失败，勿重发' session-error
grep -F '(os error 28)' session-error
echo 'use loushang::apphost;' >tests/session_denied.rs
if cargo check --frozen --test session_denied 2>session-error; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' session-error

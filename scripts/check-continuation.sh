#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/tests/continuation.rs" tests/
cp "$root/examples/continuation.rs" examples/
cargo clippy --frozen --test continuation --example continuation -- -D warnings
cargo test --frozen --test continuation
cargo build --frozen --example continuation
env -i "$CARGO_TARGET_DIR/debug/examples/continuation" >actual
diff -u - actual <<'EXPECTED'
Gold-v1 · 已重新授权，旧许可未沿用
again-7 已受理，第 3 条
未调用模型，请勿重发。
Blue-v2 · 已重新授权，旧许可未沿用
again-7 已受理，第 3 条
未调用模型，请勿重发。
EXPECTED
cat actual
printf 'use loushang::apphost; fn main() {}\n' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2>fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

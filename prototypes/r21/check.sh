#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
src="$root/prototypes/r21"
rustfmt --edition 2024 --check "$src"/*.rs
cp "$src/mock.rs" src/lib.rs
cp "$src/contract.rs" tests/
cp "$src/reopen.rs" examples/
cargo clippy --frozen --lib --test contract --example reopen -- -D warnings
cargo test --frozen --test contract
cargo build --frozen --example reopen
env -i "$CARGO_TARGET_DIR/debug/examples/reopen" >actual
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

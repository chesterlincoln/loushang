#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
mkdir -p data tests/queue_tools
cp "$root/data/lab.json" data/
cp "$root/prototypes/r26-run/guard.rs" src/lib.rs
cp "$root/prototypes/r26-run/quote.rs" examples/quote.rs
cp "$root/prototypes/r26-run/cases.rs" tests/queue_tools/metered.rs
cp "$root/tests/queue_tools.rs" tests/
echo '#[path="queue_tools/metered.rs"] mod metered;' >>tests/queue_tools.rs
rustfmt --edition 2024 --check src/lib.rs tests/queue_tools/metered.rs examples/quote.rs
cargo clippy --frozen --test queue_tools --example quote -- -D warnings
unset LOUSHANG_SYNTHETIC_SHIFT_R26
timeout 50 cargo test --frozen --test queue_tools
cargo build --frozen --example quote
env -i "$CARGO_TARGET_DIR/debug/examples/quote" >actual
printf '%s\n' '预留输出后输入超限，未发送。' '输入通过估算与原检查，已取得离线摘要。' |cmp - actual
cat actual
if env -i "$CARGO_TARGET_DIR/debug/examples/quote" >/dev/full 2>full;then exit 1;fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>rejected;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' rejected

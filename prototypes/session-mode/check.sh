#!/bin/sh
set -eu
umask 077
unset LOUSHANG_PRIVATE_TEST
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
sdk=harness
. ./scripts/check-sdk.sh
d="$root/prototypes/session-mode"
cp "$d/contract.rs" tests/mode.rs
cp "$d/example.rs" examples/mode.rs
python3 -IB "$d/attach.py"
rustfmt --edition 2024 --config skip_children=true ../src/harness/storage.rs ../src/harness/storage/inputs.rs ../src/harness/storage/discovery/retirement.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test mode --example mode -- -D warnings
cargo test --frozen --test mode -- --nocapture
cargo build --frozen --example mode
program="$CARGO_TARGET_DIR/debug/examples/mode"
mkdir one two full
(umask 0477; env -i "$program" "$PWD/one") >receipt
(umask 0277; env -i "$program" "$PWD/two") >other
cmp receipt other
grep -F '核对命名操作 order' receipt
if env -i "$program" "$PWD/one" 2>err;then exit 1;fi
grep -F '已有会话' err
if env -i "$program" "$PWD/full" >/dev/full 2>err;then exit 1;fi
grep -F 'code: 28' err
echo 'use loushang::apphost;' >tests/denied.rs
if cargo check --frozen --test denied 2>err;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' err

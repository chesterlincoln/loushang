#!/bin/sh
# 在 Rust 仓库根运行。只向 check-sdk 准备的临时 SDK 加入 Fake。
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
sample=$(cd "$(dirname "$0")" && pwd -P)
sdk=harness
. ./scripts/check-sdk.sh
dst=../src/harness/session
mkdir "$dst/custody"
cp "$sample/custody.rs" "$dst/"
cp "$sample/lab.rs" "$sample/store.rs" "$dst/custody/"
printf '\npub mod custody;\n' >> "$dst.rs"
printf '\npub use session::custody;\n' >> ../src/harness/mod.rs
cp "$sample/contract.rs" tests/
cp "$sample/archive.rs" examples/
rustfmt --edition 2024 --check "$dst/custody.rs" tests/contract.rs examples/archive.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --example archive --test contract -- -D warnings
timeout 90 cargo test --frozen --test contract
cargo build --frozen --example archive
program=$CARGO_TARGET_DIR/debug/examples/archive
env -i NO_COLOR=1 COLUMNS=40 "$program" >actual
printf '%s\n' '归档结束时，清理待核实，未签认。' '清理后原执行方签认，按原号查到第 6 条。' | cmp - actual
cat actual
if env -i "$program" > /dev/full; then exit 1; else test "$?" = 1; fi
cat >examples/forbidden.rs <<'RS'
use loushang::apphost;
use loushang::harness::{Confirmation, Execution, custody::{Executor,Observer}};
fn misuse(a: Execution, b: Confirmation, c: Observer, d: Executor) {
    a.clone();
    b.clone();
    c.settle("id");
    d.dispatch();
}
fn main() {}
RS
if cargo check --frozen --example forbidden 2>rejected; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' rejected
for missing in 'clone.*Execution' 'clone.*Confirmation' 'settle.*Observer' 'dispatch.*Executor'; do
    grep "error.*no method named.*$missing" rejected
done

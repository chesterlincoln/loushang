#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
sdk=harness
. ./scripts/check-sdk.sh
mkdir -p scripts/tool-consumer/custody
cp "$root/scripts/tool-consumer/custody/host.rs" scripts/tool-consumer/custody/
cp "$root/tests/custody.rs" tests/
cp "$root/examples/custody.rs" examples/
rustfmt --edition 2024 --check tests/custody.rs examples/custody.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --example custody --test custody -- -D warnings
timeout 90 cargo test --frozen --test custody
cargo build --frozen --example custody
program=$CARGO_TARGET_DIR/debug/examples/custody
env -i NO_COLOR=1 COLUMNS=40 "$program" >actual
printf '%s\n' '演示投递一次，原执行方已确认清理。' '另一次归档结束时，清理待核实，未签认。' '清理后原执行方签认，按原号查到第 6 条。' | cmp - actual
cat actual
if env -i "$program" >/dev/full 2>diagnostic; then exit 1; else test "$?" = 1; fi
printf '%s\n' '演示已完成，请检查输出设备。' | cmp - diagnostic
if env -i TMPDIR=/dev/null "$program" >actual 2>diagnostic; then exit 1; else test "$?" = 1; fi
test ! -s actual
printf '%s\n' '演示未确认，请检查临时目录和运行环境。' | cmp - diagnostic
cat >examples/bad.rs <<'RS'
use loushang::apphost;
use loushang::harness::{Confirmation,Execution,custody::{Admission,Custody,Recorder,Observer,Executor}};
fn forbid(a: Execution,b: Confirmation,c:Observer,d:Executor) {
    a.clone();
    b.clone();
    c.settle("id");
    d.dispatch();
}
fn misuse(book:Custody, recorder:Recorder, permit:Admission) {
    book.handle();
    recorder.dispatch();
    recorder.settle();
    permit.clone();
}
fn main() {}
RS
if cargo check --frozen --example bad 2>rejected; then exit 1; fi
test "$(grep -c '^error\[E' rejected)" = 9
grep -qF 'unresolved import `loushang::apphost`' rejected
for missing in 'clone.*Execution' 'clone.*Confirmation' 'settle.*Observer' 'dispatch.*Executor' 'handle.*Custody' 'dispatch.*Recorder' 'settle.*Recorder' 'clone.*Admission'; do
    grep -q "error.*no method named.*$missing" rejected
done
printf '%s\n' '九项反例均按预期拒绝编译。'

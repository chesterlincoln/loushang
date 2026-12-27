#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
sample=$(cd "$(dirname "$0")" && pwd -P)
sdk=harness
. ./scripts/check-sdk.sh
cp "$sample/custody.rs" ../src/harness/
printf '\npub mod custody;\n' >> ../src/harness/mod.rs
python3 -IB "$sample/attach.py"
cp "$sample/contract.rs" tests/ports.rs
cp "$sample/archive.rs" examples/
cp "$sample/host.rs" tests/
cp "$sample/host.rs" examples/
rustfmt --edition 2024 --check ../src/harness/custody.rs tests/ports.rs examples/archive.rs
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --example archive --test ports -- -D warnings
timeout 90 cargo test --frozen --test ports
cargo build --frozen --example archive
program=$CARGO_TARGET_DIR/debug/examples/archive
env -i NO_COLOR=1 COLUMNS=40 "$program" >actual
printf '%s\n' '演示投递一次，原执行方已确认清理。' | cmp - actual
cat actual
if env -i "$program" >/dev/full 2>diagnostic; then exit 1; else test "$?" = 1; fi
printf '%s\n' '演示已完成，请检查输出设备。' | cmp - diagnostic
if env -i TMPDIR=/dev/null "$program" >actual 2>diagnostic; then exit 1; else test "$?" = 1; fi
test ! -s actual
printf '%s\n' '演示未确认，请检查临时目录和运行环境。' | cmp - diagnostic
cat >examples/bad.rs <<'RS'
use loushang::apphost;
use loushang::harness::custody::{Admission,Custody,Recorder};
fn misuse(book:Custody, recorder:Recorder, permit:Admission) {
    book.handle();
    recorder.dispatch();
    recorder.settle();
    permit.clone();
}
fn main() {}
RS
if cargo check --frozen --example bad 2>rejected; then exit 1; fi
test "$(grep -c '^error\[E' rejected)" = 5
grep -qF 'unresolved import `loushang::apphost`' rejected
for missing in 'handle.*Custody' 'dispatch.*Recorder' 'settle.*Recorder' 'clone.*Admission'; do
    grep -q "error.*no method named.*$missing" rejected
done
printf '%s\n' '五项反例均按预期拒绝编译。'

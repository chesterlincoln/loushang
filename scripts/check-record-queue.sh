#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=2
sdk=harness
. ./scripts/check-sdk.sh
cargo check --offline --manifest-path ../Cargo.toml --lib
mkdir -p ../src/production
cp -R "$root/src/harnesswork" ../src/
cp -R "$root/src/production/handoff" "$root/src/production/handoff.rs" ../src/production/
echo 'pub mod harnesswork; pub mod production { pub mod handoff; }' >>../src/lib.rs
mkdir -p data
cp "$root/data/lab.json" data/
cargo clippy --offline --manifest-path ../Cargo.toml --lib -- -D warnings
mkdir -p scripts/record-consumer
cp "$root/scripts/record-consumer/desk.rs" scripts/record-consumer/
cp "$root/tests/record_queue.rs" tests/
cp "$root/examples/record_queue.rs" examples/
cargo clippy --frozen --test record_queue --example record_queue -- -D warnings
timeout 75 cargo test --frozen --test record_queue
cargo build --frozen --example record_queue
program=$CARGO_TARGET_DIR/debug/examples/record_queue
for scenario in count lost closed follow result silent intent pending; do
    env -i "$program" "$scenario" >"$scenario.txt"
    cat "$scenario.txt"
    if [ "$scenario" != count ]; then grep -q '勿重发' "$scenario.txt";fi
done
grep -q '会话未收尾，未重开' pending.txt
if env -i "$program" unknown 2>invalid; then exit 1;fi
grep -F '使用 count' invalid
if env -i "$program" count extra 2>extra; then exit 1;fi
grep -F '一次只演练' extra
grep -q '只有意图' intent.txt
grep -q '额度待核' result.txt
grep -q '缺失 1 份' silent.txt
if env -i "$program" count >/dev/full 2>full; then exit 1;fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2>err; then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' err

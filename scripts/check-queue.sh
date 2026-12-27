#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
rustfmt --edition 2024 --check scripts/queue-consumer/desk.rs scripts/queue-consumer/contract.rs scripts/queue-consumer/example.rs
sdk=harness
. ./scripts/check-sdk.sh
d=$root/scripts/queue-consumer
cp "$d/desk.rs" src/lib.rs
cp "$d/offline.rs" src/
cp "$d/contract.rs" tests/queue.rs
cp "$d/example.rs" examples/queue.rs
cargo clippy --frozen --test queue --example queue -- -D warnings
timeout 90 cargo test --frozen --test queue
cargo build --frozen --example queue
env -i "$CARGO_TARGET_DIR/debug/examples/queue" > actual
diff -u - actual <<'EXPECTED'
已收录“按件”并完成两轮离线问答。标题已撤回。
EXPECTED
cat actual
if env -i "$CARGO_TARGET_DIR/debug/examples/queue" >/dev/full 2>full; then exit 1; fi
grep -F 'code: 28' full
cat > examples/forbidden.rs <<'RS'
use loushang::apphost;
fn read_writer(i:&mut tool_consumer::Inbox<'_>) { let _ = i.session(); }
fn main() {}
RS
if cargo check --frozen --example forbidden 2>fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail
grep -F 'no method named `session`' fail

#!/bin/sh
set -eu
d=$(sh prototypes/r07/prepare.sh)
echo "$d"
cp prototypes/r07/contract.rs "$d/tests/pressure.rs"
cp prototypes/r07/example.rs "$d/examples/attempts.rs"
git show b707ab453:tests/deadlines.rs >"$d/tests/deadlines.rs"
git show b707ab453:tests/transmissions.rs >"$d/tests/transmissions.rs"
cd "$d"
export CARGO_BUILD_BUILD_DIR="$PWD/target" CARGO_TARGET_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo build --offline -p loushang --lib
cargo clippy --frozen --example attempts --test pressure -- -D warnings
cargo test --frozen --test pressure
cargo test --frozen --test transmissions -- same_error_distinct_attempts_then_success only_started_attempts_get_slots_even_if_send_is_skipped --exact
cargo test --frozen --test deadlines consumer_stalls_do_not_look_like_provider_stalls_but_still_cost_total_time -- --exact
cargo test --frozen --test deadlines empty_parts_cannot_extend_an_idle_call -- --exact
cargo build --frozen --example attempts
target/debug/examples/attempts >receipt
cat receipt
diff -u - receipt <<'EXPECTED'
本地模拟，第一次收到 503。第二次记录失败，未进入发送。
请核对记录和服务端回执，勿自动重发。
EXPECTED
if target/debug/examples/attempts >/dev/full; then exit 1; else test "$?" = 1; fi
sha256sum Cargo.lock tests/pressure.rs tests/deadlines.rs tests/transmissions.rs examples/attempts.rs target/debug/examples/attempts

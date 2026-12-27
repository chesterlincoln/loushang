#!/bin/sh
# 在根目录运行，使用 R11 可追溯的独立消费入口。
set -eu
umask 077
p=$PWD/prototypes/r12-13
base=$(mktemp -d "${TMPDIR:-/tmp}/shift.XXXXXXXX")
base=$(cd "$base" && pwd -P)
trap 'rm -rf -- "$base"' EXIT
git archive -o "$base/source.tar" e82247ceceb8a9e6bdf88bf5e154538d1e0ea911 \
    src/ai src/agent Cargo.toml Cargo.lock scripts/agent-consumer scripts/check-sdk.sh \
    data/models.json data/lab.json data/route.json tests/mail.rs
tar xf "$base/source.tar" -C "$base"
(
    cd "$base"
    export TMPDIR=$base CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    sdk=agent
    set -- --consumer
    . ./scripts/check-sdk.sh
    # 仅在临时消费工程显式开启通知及计时。
    sed -i 's/"macros", "rt"/"macros", "rt", "sync", "time"/' Cargo.toml
    grep -Fx 'tokio = { version = "1", features = ["macros", "rt", "sync", "time"] }' Cargo.toml
    cp "$p"/shift.rs "$p"/inbox.rs .
    cp "$p"/tests/inputs.rs "$p"/tests/cursor.rs "$base/tests/mail.rs" tests/
    cp "$p"/examples/counter.rs "$p"/examples/watch.rs examples/
    rustfmt --check --edition 2024 shift.rs tests/inputs.rs tests/cursor.rs examples/counter.rs examples/watch.rs
    cargo clippy --frozen --test inputs --test cursor --example counter --example watch -- -D warnings
    cargo build --frozen --test inputs --test cursor --test mail --example counter --example watch
    verify() {
        passed=$1
        shift
        timeout 20s cargo test --frozen "$@" > result || { cat result; exit 1; }
        cat result
        grep -q "^test result: ok\. $passed passed; 0 failed; 0 ignored;" result
    }
    verify 3 --test inputs
    verify 3 --test cursor
    verify 1 --test mail follow_up_alone_cannot_release_wait -- --exact
    for example in counter watch; do
        timeout 10s env -i "$CARGO_TARGET_DIR/debug/examples/$example" > "$example.actual"
        diff -u "$p/$example.expected" "$example.actual"
        cat "$example.actual"
    done
)

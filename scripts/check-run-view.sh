#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/tests/run_view.rs" tests/
cp "$root/examples/run_view.rs" examples/
rustfmt --edition 2024 --check tests/run_view.rs examples/run_view.rs
cargo clippy --frozen --test run_view --example run_view -- -D warnings
timeout 60 cargo test --frozen --test run_view
cargo build --frozen --example run_view
demo=$(mktemp -d "$PWD/demo.XXXXXX")
(
    cd "$demo"
    exe="$CARGO_TARGET_DIR/debug/examples/run_view"
    env -i "$exe" save
    find desk-data -type f -exec sha256sum {} + | sort >before
    env -i "$exe" read >actual
    printf '%s\n' '原会话已记录正常结束，回复在第2条。无实时预览。' | cmp - actual
    cat actual
    if env -i "$exe" save; then exit 1; fi
    if env -i "$exe" read >/dev/full; then exit 1; fi
    find desk-data -type f -exec sha256sum {} + | sort | cmp - before
)
echo 'use loushang::apphost; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>rejected;then exit 1;fi
grep -F 'unresolved import `loushang::apphost`' rejected

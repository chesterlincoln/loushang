#!/bin/sh
set -eu
sdk=harness
. ./scripts/check-sdk.sh
cp "$root/tests/rename_lookup.rs" tests/
cp "$root/examples/rename_lookup.rs" examples/
cargo clippy --frozen --test rename_lookup --example rename_lookup -- -D warnings
cargo test --frozen --test rename_lookup
cargo build --frozen --example rename_lookup
exe="$CARGO_TARGET_DIR/debug/examples/rename_lookup"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
echo '原改名在第 1 条，当前标题 "复核中"' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" > /dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

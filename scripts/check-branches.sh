#!/bin/sh
set -eu
sdk=harness
. ./scripts/check-sdk.sh
p="$root/scripts/tool-consumer"
cp "$p/site.rs" .
cp "$p/examples/route.rs" examples/
cp "$p/tests/branches.rs" tests/
cargo clippy --frozen --test branches --example route -- -D warnings
cargo test --frozen --test branches
cargo build --frozen --example route
exe="$CARGO_TARGET_DIR/debug/examples/route"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
echo 'draft → alternative，从原来的 2 条中复制 1 条，尚未接管' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" >/dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

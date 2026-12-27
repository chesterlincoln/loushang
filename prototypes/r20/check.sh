#!/bin/sh
set -eu
sdk=harness
. ./scripts/check-sdk.sh
src="$root/prototypes/r20"
mkdir ../src/harness/session/naming
cp "$src/mock.rs" ../src/harness/session/naming/
echo 'mod mock;' >> ../src/harness/session/naming.rs
cp "$src/lookup.rs" examples/
cp "$src/contract.rs" tests/
cargo clippy --frozen --test contract --example lookup -- -D warnings
cargo test --frozen --test contract
cargo build --frozen --example lookup
exe="$CARGO_TARGET_DIR/debug/examples/lookup"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
echo '原改名在第 1 条，当前标题 "复核中"' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" > /dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

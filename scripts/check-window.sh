#!/bin/sh
# 在只含 Harness 及其依赖的 SDK 中，用外部调用者复查窗口。
set -eu
umask 077
sdk=harness
. ./scripts/check-sdk.sh
mkdir data
cp "$root/data/route.json" data/
cp "$root/tests/context_window.rs" tests/
cp "$root/examples/context_window.rs" examples/
cargo metadata --offline --filter-platform "$platform" --manifest-path ../Cargo.toml --format-version 1 >/dev/null
cargo clippy --frozen --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test context_window --example context_window -- -D warnings
cargo test --frozen --test context_window
cargo build --frozen --example context_window
exe="$CARGO_TARGET_DIR/debug/examples/context_window"
env -i "$exe" >receipt
cat receipt
grep -Fqx '未选模型，余量未知' receipt
grep -Eqx '^估算输入[0-9]+ 预留输出512 余量[0-9]+$' receipt
grep -Fqx '缩窗后容量不足，未发送' receipt
LC_ALL=C awk -F'[^0-9]+' 'NR==2 {if ($2 + $4 != 3276) exit 1}' receipt
test "$(wc -l <receipt)" -eq 3
if env -i "$exe" >/dev/full 2>full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::production; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>fail; then exit 1; fi
grep -F 'unresolved import `loushang::production`' fail

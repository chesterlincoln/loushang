#!/bin/sh
set -eu
umask 077
sdk=harness
. ./scripts/check-sdk.sh
p="$root/prototypes/r26"
cp "$p/mock.rs" ../src/harness/context/window.rs
printf '\npub mod window;\n' >>../src/harness/context.rs
cat "$p/meter.rs" >>../src/harness/model_input/encode.rs
cp "$p/tests/fit.rs" tests/
cp "$p/examples/room.rs" examples/
cp "$root/data/route.json" .
cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --manifest-path ../Cargo.toml --format-version 1 >/dev/null
cargo clippy --frozen --manifest-path ../Cargo.toml --lib -- -D warnings
cargo clippy --frozen --test fit --example room -- -D warnings
cargo test --frozen --test fit
cargo build --frozen --example room
exe="$CARGO_TARGET_DIR/debug/examples/room"
env -i "$exe" > receipt
cat receipt
grep -Fqx '未选模型，余量未知' receipt
grep -Eqx '^估算输入 [0-9]+，预留输出 512，余量 [0-9]+$' receipt
grep -Fqx '缩窗后容量不足，未发送' receipt
LC_ALL=C awk -F'[^0-9]+' 'NR==2 {if ($2 + $4 != 3276) exit 1}' receipt
test "$(wc -l <receipt)" -eq 3
if env -i "$exe" >/dev/full 2> full;then exit 1;else test "$?" = 1;fi
grep -F 'code: 28' full
echo 'use loushang::production; fn main() {}' >examples/forbidden.rs
if cargo check --frozen --example forbidden 2>fail;then exit 1; fi
grep -F 'unresolved import `loushang::production`' fail

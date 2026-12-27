#!/bin/sh
# 从根目录运行，独立下游只引入审核过的四个模块。
set -eu
if [ "$#" -ne 0 ]; then
    echo "用法  sh scripts/check-harness.sh" >&2
    exit 2
fi
sdk=harness
. ./scripts/check-sdk.sh

source="$root/scripts/tool-consumer"
cp "$source/offline.rs" .
cp "$source/examples/managed.rs" examples/
mkdir tests/managed
for file in main policy model recovery; do
    cp "$source/tests/managed/$file.rs" tests/managed/
done
cp ../data/route.json tests/managed/

# 只在隔离工程添加反例，不随正向示例构建。
printf 'use loushang::apphost;\nuse loushang::production;\nfn main() {}\n' > examples/forbidden.rs
mkdir run
export TMPDIR="$PWD/run"
cargo fmt --package tool-consumer -- --check
cargo clippy --frozen --lib --test tools --test managed --example tools --example managed -- -D warnings

check_client() {
    cargo test --frozen --test "$1" > "$1.log" || { cat "$1.log"; exit 1; }
    cat "$1.log"
    grep -q "^test result: ok\. $2 passed; 0 failed; 0 ignored;" "$1.log"
    cargo build --frozen --example "$1"
    exe="$CARGO_TARGET_DIR/debug/examples/$1"
    (cd run && env -i TMPDIR="$PWD" "$exe") > "$1.receipt"
    cat "$1.receipt"
    if (cd run && env -i TMPDIR="$PWD" "$exe") > /dev/full 2> "$1.full"; then exit 1; else test "$?" = 1; fi
    grep -F 'code: 28' "$1.full"
}

check_client tools 4
diff -u - tools.receipt <<'EXPECTED'
archive 用户拒绝了本次操作，实际记录 0 次
archive 已记录，实际记录 1 次
bookmark 用户拒绝了本次操作，实际记录 0 次
bookmark 已记录，实际记录 1 次
EXPECTED
check_client managed 15
diff -u - managed.receipt <<'EXPECTED'
关闭归档后，候选工具有 0 项
恢复后仍需批准。模型已收到拒绝，实际归档 0 项。
EXPECTED
if cargo build --frozen --example forbidden 2> forbidden.log; then exit 1; else test "$?" = 101; fi
grep -Fx 'error[E0432]: unresolved import `loushang::production`' forbidden.log
grep -Fx 'error[E0432]: unresolved import `loushang::apphost`' forbidden.log

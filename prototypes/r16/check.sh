#!/bin/sh
# 使用已冻结的 desk 清单、AI 和 Agent。仅替换临时 client 的下游文件。
set -eu
umask 077
unset CDPATH
p=$(pwd -P)/prototypes/r16
tmp=$(mktemp -d "${TMPDIR:-/tmp}/r16.XXXXXXXX")
tmp=$(cd "$tmp" && pwd -P)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/base"
git archive -o "$tmp/source.tar" 74269e7ed779cacf03f5603a522ffb76c497f296 \
    src/agent src/ai Cargo.lock Cargo.toml data/lab.json data/models.json data/route.json \
    scripts/check-sdk.sh scripts/agent-consumer
tar xf "$tmp/source.tar" -C "$tmp/base"
(
    cd "$tmp/base"
    export TMPDIR=$tmp CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    sdk=agent
    set -- --consumer
    . ./scripts/check-sdk.sh
    cp "$p/lib.rs" "$p/work.rs" "$p/offline.rs" src/
    cp "$p/contract.rs" tests/
    cp "$p/example.rs" examples/desk.rs
    cargo fmt --package desk -- --check
    cargo clippy --frozen --all-targets -- -D warnings
    cargo build --frozen --tests --examples
    timeout 20s cargo test --frozen --test contract > result || { cat result; exit 1; }
    cat result
    grep -q '^test result: ok\. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;' result
    mkdir empty
    exe=$CARGO_TARGET_DIR/debug/examples/desk
    (cd empty && timeout 10s env -i "$exe") > actual
    printf '第1版经只读检查退回，第2版周一10点开馆，待复核\n' > expected
    cmp expected actual
    cat actual
    if (cd empty && timeout 10s env -i "$exe") > /dev/full 2> error; then exit 1; else test "$?" = 1; fi
    grep -F 'code: 28' error
    echo '写满设备按预期退出 1'
    printf 'use loushang::harness;\nfn main() {}\n' > examples/forbidden.rs
    if cargo check --frozen --example forbidden 2> error; then exit 1; else test "$?" = 101; fi
    grep -Fx 'error[E0432]: unresolved import `loushang::harness`' error
    echo '误引 Harness 按预期编译失败'
)

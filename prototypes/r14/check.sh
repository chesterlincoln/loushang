#!/bin/sh
# 从项目根运行，固定使用 R11 的隔离 SDK 和下游依赖。
set -eu
umask 077
unset CDPATH
p=$(pwd -P)/prototypes/r14
rustfmt --edition 2024 --check "$p/lib.rs" "$p/contract.rs" "$p/example.rs"
base=$(mktemp -d "${TMPDIR:-/tmp}/r14.XXXXXXXX")
base=$(cd "$base" && pwd -P)
echo "R14 $base"
git archive -o "$base/sdk.tar" e82247ceceb8a9e6bdf88bf5e154538d1e0ea911 \
    scripts/check-sdk.sh scripts/agent-consumer src/ai src/agent \
    data/models.json data/lab.json data/route.json Cargo.toml Cargo.lock
cd "$base"
tar xf sdk.tar
(
    sdk=agent
    set -- --consumer
    export TMPDIR="$(dirname "$base")" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
    . ./scripts/check-sdk.sh
    cp "$p/lib.rs" "$p/offline.rs" src/
    cp "$p/contract.rs" tests/
    cp "$p/example.rs" examples/desk.rs
    cargo clippy --frozen --all-targets -- -D warnings
    cargo test --frozen --test contract
    cargo run --frozen --example desk > actual
    printf '纸已查，墨待核，笔未派发\n核实后剩 1 轮，1 次工具\n纸有货，墨缺货，笔未查\n' > expected
    cmp expected actual
    cat actual
    if [ -c /dev/full ]; then
        if cargo run --frozen --example desk > /dev/full 2> error; then exit 1; fi
        grep -E 'StorageFull|code: 28' error
    fi
    # 仅切换离线模型的回复方式，两次都使用相同的下游程序。
    sed -i 's/"stream": true/"stream": false/' ../data/lab.json
    grep -q '"stream": false' ../data/lab.json
    cargo test --frozen --test contract
    cargo run --frozen --example desk > full
    cmp expected full
    printf 'use loushang::harness;\nfn main() {}\n' > examples/forbidden.rs
    if cargo check --frozen --example forbidden 2> forbidden.log; then exit 1; fi
    grep -F 'error[E0432]: unresolved import `loushang::harness`' forbidden.log
)
echo 'R14 OK'

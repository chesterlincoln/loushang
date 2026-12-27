#!/bin/sh
# 由 check-agent.sh --consumer 在独立的 desk 工程里载入。
set -eu
source="$root/scripts/agent-consumer"
mkdir src/shift src/budget src/audit src/roles run
cp "$source/src/roles/offline.rs" "$source/src/roles/work.rs" "$source/src/roles/tests.rs" src/roles/
cp "$source/src/audit/device.rs" "$source/src/audit/offline.rs" src/audit/
cp "$source/src/roles.rs" "$source/src/audit.rs" "$source/src/shift.rs" "$source/src/budget.rs" src/
cp "$source/src/shift/inbox.rs" src/shift/
cp "$source/src/budget/inventory.rs" src/budget/
cp "$source/tests/roles.rs" "$source/tests/audit.rs" "$source/tests/inputs.rs" "$source/tests/cursor.rs" "$source/tests/budget.rs" "$root/tests/mail.rs" tests/
cp "$source/examples/roles.rs" "$source/examples/audit.rs" "$source/examples/counter.rs" "$source/examples/watch.rs" "$source/examples/budget.rs" examples/

check_contract() {
    count=$1
    shift
    timeout 20s cargo test --frozen "$@" > result || { cat result; exit 1; }
    cat result
    filtered=0
    if [ "$2" = mail ]; then filtered='[0-9][0-9]*'; fi
    grep -q "^test result: ok\\. $count passed; 0 failed; 0 ignored; 0 measured; $filtered filtered out;" result
}

check_example() {
    exe="$CARGO_TARGET_DIR/debug/examples/$1"
    (cd run && timeout 10s env -i "$exe") > actual
    diff -u "$source/$1.expected" actual
    cat actual
    if (cd run && timeout 10s env -i "$exe") > /dev/full 2> write-error; then exit 1; else test "$?" = 1; fi
    grep -Fq 'code: 28' write-error
    echo "$1 通过写满设备反例（预期退出 1，ENOSPC）"
}

cargo fmt --package desk -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen --tests --examples
check_contract 4 --test contract
check_contract 5 --test inputs
check_contract 1 --test mail follow_up_alone_cannot_release_wait -- --exact
check_contract 4 --test cursor
check_contract 8 --test budget
check_contract 9 --test audit
check_contract 2 --lib roles::tests
check_contract 8 --test roles
for example in desk counter watch budget audit roles; do check_example "$example"; done

# 只改临时库的离线模型，复用同一份分段查询程序和测试。
grep -q '"stream": true' ../data/lab.json
sed -i 's/"stream": true/"stream": false/' ../data/lab.json
grep -q '"stream": false' ../data/lab.json
echo '切换到完整回复，复核分段查询'
cargo build --frozen --test budget --example budget
check_contract 8 --test budget
check_example budget

printf 'use loushang::harness;\nfn main() {}\n' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> forbidden.log; then exit 1; else test "$?" = 101; fi
grep -Fxq 'error[E0432]: unresolved import `loushang::harness`' forbidden.log
echo '通过依赖隔离反例（误引 Harness 按预期触发 E0432）'

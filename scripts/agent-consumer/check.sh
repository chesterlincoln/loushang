#!/bin/sh
# 由 check-agent.sh --consumer 在独立的 desk 工程里载入。
set -eu
cargo fmt --package desk -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --test contract > contract.log || { cat contract.log; exit 1; }
cat contract.log
grep -q '^test result: ok\. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;' contract.log

cargo build --frozen --example desk
exe="$CARGO_TARGET_DIR/debug/examples/desk"
mkdir run
(cd run && env -i "$exe") > actual
diff -u - actual <<'EXPECTED'
查询结果已记入工单，剩一轮答复
现有7件
EXPECTED
cat actual
if (cd run && env -i "$exe") > /dev/full 2> write-error; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' write-error

printf 'use loushang::harness;\nfn main() {}\n' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> forbidden.log; then exit 1; else test "$?" = 101; fi
grep -Fx 'error[E0432]: unresolved import `loushang::harness`' forbidden.log

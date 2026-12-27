#!/bin/sh
# 在仓库根目录启动。只给临时 SDK 加入审批交互原型，保留原 Session 和 Agent。
set -eu
base=da19cceccf1bf0bc5c205f6bd4bc5b1d4874eaa2
lab=$(mktemp -d "${TMPDIR:?}/r32.XXXXXXXX")
lab=$(cd "$lab" && pwd -P)
echo "$lab"
mkdir "$lab/base"
git archive "$base" Cargo.toml Cargo.lock src/ai src/agent src/harness src/foundation data scripts/tool-consumer scripts/check-sdk.sh > "$lab/base.tar"
tar -xf "$lab/base.tar" -C "$lab/base"
cp prototypes/r32/*.rs prototypes/r32/bridge.diff "$lab/"
cd "$lab/base"
export TMPDIR="$lab" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
sdk=harness
. ./scripts/check-sdk.sh

patch -s -p1 -d .. < "$lab/bridge.diff"
mkdir -p ../src/harness/governance tests/support examples/support
cp "$lab/approval.rs" ../src/harness/governance/
cp "$lab/base/scripts/tool-consumer/offline.rs" tests/
cp "$lab/contract.rs" tests/
cp "$lab/example.rs" examples/approval.rs
for dir in tests examples; do cp "$lab/support.rs" "$dir/support/mod.rs"; done

rustfmt --edition 2024 --check ../src/harness/governance.rs tests/contract.rs examples/approval.rs
cargo clippy --frozen --test contract --example approval -- -D warnings
cargo test --frozen --test contract --test tools
cargo build --frozen --example approval
exe="$PWD/target/debug/examples/approval"
mkdir "$lab/run"
run_example() (
    cd "$lab/run"
    env -i TMPDIR="$PWD" "$exe"
)
run_example > "$lab/receipt"
cat "$lab/receipt"
grep -Eq '^归档当前条目，提案 3，截止 Unix 秒上界 [0-9]+$' "$lab/receipt"
tail -n +2 "$lab/receipt" > "$lab/detail"
diff -u - "$lab/detail" <<'EXPECTED'
archive {"note":"已校对"}，归档，收件箱/42，保留原件，按原文追加批注，读取当前条目，写入本地归档箱，增加一份副本，不外发
已核实本地归档 1 项
EXPECTED
if run_example > /dev/full 2>"$lab/full.log"; then exit 1; else test $? = 1; fi
grep -F '请核对原会话，不要重新提交' "$lab/full.log"
test -z "$(ls -A "$lab/run")"
cat > tests/forbidden.rs <<'RS'
use loushang::apphost;
use loushang::production;
use loushang::harness::governance::approval::Review;
fn forge(item: Review<'_>) { item.approve(); }
RS
if cargo check --frozen --test forbidden 2>"$lab/forbidden.log"; then exit 1; else test $? = 101; fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' "$lab/forbidden.log"
grep -F 'error[E0432]: unresolved import `loushang::production`' "$lab/forbidden.log"
grep -F 'error[E0599]: no method named `approve`' "$lab/forbidden.log"
sha256sum Cargo.lock ../src/harness/governance.rs ../src/harness/governance/approval.rs ../src/harness/managed.rs ../src/harness/managed/product.rs tests/contract.rs tests/offline.rs tests/support/mod.rs examples/approval.rs examples/support/mod.rs "$exe"

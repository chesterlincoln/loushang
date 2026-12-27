#!/bin/sh
# 仅更改临时 SDK 中的模块可见性和原型入口。
set -eu
base=bffa6c0fa246eb0bfa51875ea6bd782fa9fe6217
lab=$(mktemp -d "${TMPDIR:?}/binding.XXXXXXXX")
lab=$(cd "$lab" && pwd -P)
echo "$lab"
mkdir "$lab/base"
git archive "$base" Cargo.toml Cargo.lock src/ai src/agent src/harness src/foundation data scripts/tool-consumer scripts/check-sdk.sh > "$lab/base.tar"
tar -xf "$lab/base.tar" -C "$lab/base"
cp prototypes/r31-binding/*.rs "$lab/"
cd "$lab/base"
export TMPDIR="$lab" CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
sdk=harness
. ./scripts/check-sdk.sh

# 进入独立下游。重用 A 的私有身份检查，扩大到同一 Harness 内部。
sed -i 's/^    fn check(\&self, expected:/    pub(super) fn check(\&self, expected:/' ../src/harness/tools.rs
cp "$lab/managed.rs" ../src/harness/
printf '\npub mod managed;\n' >> ../src/harness/mod.rs
mkdir tests/offline examples/offline
cp "$lab/contract.rs" tests/
cp "$lab/base/data/route.json" tests/
cp "$lab/example.rs" examples/binding.rs
for target in tests examples; do cp "$lab/offline.rs" "$target/offline/mod.rs"; done
rustfmt --edition 2024 --check ../src/harness/managed.rs tests/contract.rs examples/binding.rs
cargo clippy --frozen --test contract --example binding -- -D warnings
if ! cargo test --frozen --test contract > "$lab/tests.log"; then cat "$lab/tests.log"; exit 1; fi
cat "$lab/tests.log"
grep -q '^test result: ok. 9 passed; 0 failed; 0 ignored;' "$lab/tests.log"
cargo build --frozen --example binding
exe="$PWD/target/debug/examples/binding"
mkdir "$lab/run"
run_example() (
    cd "$lab/run"
    env -i TMPDIR="$PWD" "$exe"
)
run_example > "$lab/receipt"
cat "$lab/receipt"
diff -u - "$lab/receipt" <<'EXPECTED'
关闭归档后，候选工具有 0 项
恢复后仍需批准。模型已收到拒绝，实际归档 0 项。
EXPECTED
if run_example >/dev/full 2>"$lab/full.log"; then exit 1; else test $? = 1; fi
grep -F 'code: 28' "$lab/full.log"
test -z "$(ls -A "$lab/run")"
lib=$(find target -name 'libloushang-*.rlib' -type f)
printf 'use loushang::apphost;\nuse loushang::production;\n' > tests/forbidden.rs
if cargo check --frozen --test forbidden 2>"$lab/forbidden.log"; then
    exit 1
else
    test $? = 101
fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' "$lab/forbidden.log"
grep -F 'error[E0432]: unresolved import `loushang::production`' "$lab/forbidden.log"
sha256sum Cargo.lock ../src/harness/mod.rs ../src/harness/tools.rs ../src/harness/managed.rs tests/contract.rs tests/route.json tests/offline/mod.rs examples/binding.rs examples/offline/mod.rs "$lib" "$exe" "$(find target -type f -name 'contract-*' -executable)"

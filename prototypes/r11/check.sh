#!/bin/sh
# 从仓库根目录执行。保留目录供审查失败场景和锁文件。
set -eu
umask 077
p=prototypes/r11
rustfmt --check --edition 2024 "$p/lib.rs" "$p/contract.rs" "$p/example.rs"
dir=$(sh "$p/prepare.sh")
echo "R11 $dir"
cp "$p/lib.rs" "$p/offline.rs" "$dir/src/"
cp "$p/contract.rs" "$dir/tests/"
cp "$p/example.rs" "$dir/examples/desk.rs"
cd "$dir"
mkdir data
cp sdk/data/lab.json data/
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
cargo tree --offline -e normal > dependencies.txt
python3 - <<'PY'
import tomllib
def packages(path):
    with open(path, "rb") as f:
        return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in tomllib.load(f)["package"]}
extra = packages("Cargo.lock") - packages("sdk/Cargo.lock")
if extra != {("desk", "0.0.0", None, None)}:
    raise SystemExit(f"Unexpected dependencies: {extra}")
print("锁定版本和校验值与基线一致")
PY
cargo clippy --frozen -j4 --all-targets -- -D warnings
cargo test --frozen -j4 --test contract
cargo run --frozen -j4 --example desk > actual
printf '查询结果已记入工单，剩一轮答复\n现有7件\n' > expected
cmp expected actual
cat actual
if [ -c /dev/full ]; then
    if target/debug/examples/desk > /dev/full 2> write-error; then exit 1; fi
    grep 'StorageFull\|code: 28' write-error
fi
printf 'use loushang::harness;\nfn main() {}\n' > examples/forbidden.rs
if cargo check --frozen -j4 --example forbidden 2> forbidden.log; then exit 1; fi
grep -F 'error[E0432]: unresolved import `loushang::harness`' forbidden.log
mv examples/forbidden.rs forbidden.rs
echo 'R11 OK'

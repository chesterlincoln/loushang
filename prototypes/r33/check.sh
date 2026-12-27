#!/bin/sh
# 只在临时目录导出 R17、R32 的正式实现，接入独立下游。
set -eu
umask 077
unset CDPATH
here=$(pwd -P)/prototypes/r33
tmp=$(mktemp -d "${TMPDIR:-/tmp}/authority.XXXXXXXX")
tmp=$(cd "$tmp" && pwd -P)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp/sdk" "$tmp/src" "$tmp/examples" "$tmp/tests"
git archive -o "$tmp/sdk.tar" b0148e5dda8bd9a81d75523b2c938253ae85c89e \
    src/ai src/agent src/foundation src/harness src/hosting Cargo.lock Cargo.toml \
    data/models.json data/lab.json data/route.json
cd "$tmp"
tar xf sdk.tar -C sdk
cp sdk/Cargo.lock .
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod ai;
pub mod agent;
pub mod foundation;
pub mod harness;
pub mod hosting;
RS
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(serde|serde_json|async-trait|jsonschema|url|reqwest|sha1|sha2|getrandom|uuid|similar|flate2|rustix|tempfile|base64|tokio-util) =/p' sdk/Cargo.toml > manifest
echo 'tokio = { version = "1", features = ["rt","macros","sync","time"] }' >> manifest
mv manifest sdk/Cargo.toml
cat > Cargo.toml <<'TOML'
[package]
name = "custody"
version = "0.1.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
async-trait = "0.1"
serde_json = "1"
tempfile = "3"
tokio = { version = "1", features = ["rt","macros","sync","time"] }
TOML
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
cp "$here/lib.rs" "$here/job.rs" "$here/ports.rs" src/
cp "$here/contract.rs" tests/
cp "$here/example.rs" examples/transfer.rs
mkdir run
export TMPDIR="$PWD/run"
platform=$(rustc -vV | sed -n "s/^host: //p")
cargo metadata --offline --format-version 1 --filter-platform "$platform" >/dev/null
python3 - <<'PY'
from pathlib import Path
import tomllib
def packages(path):
    return {(p["name"],p["version"],p.get("source"),p.get("checksum"))
            for p in tomllib.loads(Path(path).read_text())["package"]}
actual=packages("Cargo.lock")
if actual-packages("sdk/Cargo.lock")!={("custody","0.1.0",None,None)}:
    raise SystemExit("依赖偏离主锁")
print("已核对主锁子集与消费工程",len(actual),"项")
PY
cargo fmt --package custody -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen --test contract --example transfer
timeout 25s cargo test --frozen --test contract >result || { cat result; exit 1; }
cat result
grep -q '^test result: ok\. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;' result
exe="$PWD/target/debug/examples/transfer"
(cd run && timeout 10s env -i TMPDIR="$PWD" "$exe") >actual
printf '归档启动后接管，原执行者核实 1 份并完成清理。\n' | cmp - actual
cat actual
if (cd run && timeout 10s env -i TMPDIR="$PWD" "$exe") >/dev/full 2>error; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' error
cat >examples/forbidden.rs <<'RS'
use loushang::apphost;
use custody::{Control,Ticket};
fn impersonate(control:Control,ticket:Ticket) {
    ticket.confirm(loushang::harness::Disposition::Succeeded);
    control.maintain();
}
fn main(){}
RS
if cargo check --frozen --example forbidden 2>error; then exit 1; else test "$?" = 101; fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' error
grep -F 'error[E0599]: no method named `confirm`' error
grep -F 'error[E0599]: no method named `maintain`' error
test -z "$(ls -A run)"
echo '写满退出 1、越界编译退出 101、临时目录清理均符合预期'

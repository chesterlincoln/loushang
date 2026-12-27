#!/bin/sh
# 仓库根执行。临时 SDK 仅装入 R17、R32、R33 和它们的下层依赖。
set -eu
umask 077
unset CDPATH
here=$(pwd -P)/scripts/custody-consumer
tmp=$(mktemp -d "${TMPDIR:-/tmp}/authority.XXXXXXXX")
tmp=$(cd "$tmp" && pwd -P)
trap 'rm -rf -- "$tmp"' EXIT
mkdir -p "$tmp/sdk/src" "$tmp/sdk/data"
cp Cargo.lock Cargo.toml "$tmp/sdk/"
cp -R src/ai src/agent src/foundation src/harness src/hosting "$tmp/sdk/src/"
cp data/models.json data/lab.json data/route.json "$tmp/sdk/data/"
cp -R "$here/src" "$here/tests" "$here/examples" "$here/Cargo.toml" "$tmp/"
cd "$tmp"
cp sdk/Cargo.lock .
cat > sdk/src/lib.rs <<'RS'
#![forbid(unsafe_code)]
pub mod ai;
pub mod agent;
pub mod foundation;
pub mod harness;
pub mod hosting;
RS
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(serde|serde_json|async-trait|jsonschema|url|reqwest|sha1|sha2|getrandom|uuid|similar|flate2|nix|rustix|tempfile|base64|tokio-util) =/p' sdk/Cargo.toml > manifest
echo 'tokio = { version = "1", features = ["rt","macros","sync","time"] }' >> manifest
mv manifest sdk/Cargo.toml
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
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
rustfmt --edition 2024 --check sdk/src/harness/governance/control.rs
cargo fmt --package custody -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo build --frozen --test contract --example transfer
timeout 25s cargo test --frozen --test contract >result || { cat result; exit 1; }
cat result
grep -q '^test result: ok\. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;' result
exe="$PWD/target/debug/examples/transfer"
(cd run && timeout 10s env -i TMPDIR="$PWD" "$exe") >actual
printf '已接管，原执行者仍在核实。\n归档启动后接管，原执行者核实 1 份并完成清理。\n' | cmp - actual
cat actual
if (cd run && timeout 10s env -i TMPDIR="$PWD" "$exe") >/dev/full 2>error; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' error
cat >examples/forbidden.rs <<'RS'
use loushang::apphost;
use custody::Control;
use loushang::harness::governance::control::{Controller,Ticket};
fn impersonate(control:Control,ticket:Ticket,issuer:Controller) {
    ticket.confirm(loushang::harness::Disposition::Succeeded);
    control.maintain();
    issuer.finish();
}
fn main(){}
RS
if cargo check --frozen --example forbidden 2>error; then exit 1; else test "$?" = 101; fi
grep -F 'error[E0432]: unresolved import `loushang::apphost`' error
grep -F 'error[E0599]: no method named `confirm`' error
grep -F 'error[E0599]: no method named `maintain`' error
grep -F 'error[E0599]: no method named `finish`' error
test -z "$(ls -A run)"
echo '写满退出 1、越界编译退出 101、临时目录清理均符合预期'

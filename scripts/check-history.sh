#!/bin/sh
# 从仓库根执行。使用与 AI 消费者相同的直接依赖，先验原入口，再加入宿主。
set -eu
umask 077
unset CDPATH
root=$(pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/loushang-history.XXXXXXXX")
work=$(cd "$work" && pwd -P)
trap 'cd "$root" && rm -rf -- "$work"' EXIT
cache=${HISTORY_BUILD_ROOT:-$work}
export CARGO_TARGET_DIR="$cache/target" CARGO_BUILD_BUILD_DIR="$cache/build"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
mkdir -p "$work/src" "$work/data" "$work/tests" "$work/examples/attempt_guard"
cp -R src/ai "$work/src/"
printf '#![forbid(unsafe_code)]\npub mod ai;\n' > "$work/src/lib.rs"
cp data/lab.json data/route.json data/models.json "$work/data/"
cp Cargo.lock "$work/"
sed -n '1,9p; /^\(serde\|serde_json\|url\|async-trait\|jsonschema\|tokio\|tokio-util\|uuid\|base64\|reqwest\) =/ {
    /test-util/d
    s/, "process"//
    s/, "signal"//
    p
}' Cargo.toml > "$work/Cargo.toml"
cat >>"$work/Cargo.toml" <<'TOML'
[dev-dependencies]
tokio = { version = "1", features = ["test-util"] }
TOML
cp examples/attempt_guard.rs "$work/examples/"
cp examples/attempt_guard/shutdown.rs "$work/examples/attempt_guard/"
cp tests/attempt_guard.rs tests/transport_port.rs "$work/tests/"
cd "$work"
check_lock() {
    cargo metadata --offline --format-version 1 --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" >/dev/null
    python3 - "$root/Cargo.lock" "$1" <<'PY'
import sys, tomllib
def packages(path):
    with open(path, "rb") as f:
        return {(p["name"],p["version"],p.get("source"),p.get("checksum")) for p in tomllib.load(f)["package"]}
extra = packages("Cargo.lock") - packages(sys.argv[1])
expected = {("history-consumer", "0.1.0", None, None)} if sys.argv[2] == "client" else set()
if extra != expected:
    raise SystemExit("隔离依赖与主锁不符")
print(sys.argv[2], len(packages("Cargo.lock")), "项已核对")
PY
}
check_lock sdk
cargo test --frozen --test attempt_guard --test transport_port
cargo run --frozen --example attempt_guard

mkdir -p src/apphost scripts/history-consumer
cp -R "$root/src/apphost/selection" "$root/src/apphost/selection.rs" "$root/src/apphost/history.rs" src/apphost/
printf 'pub mod apphost;\n' >> src/lib.rs
printf 'pub mod history;\npub mod selection;\n' >src/apphost/mod.rs
cargo fmt -- --check
cargo clippy --frozen --lib --examples --tests -- -D warnings
cd scripts/history-consumer
for path in Cargo.toml src tests examples; do cp -R "$root/scripts/history-consumer/$path" .; done
cp "$root/Cargo.lock" .
check_lock client
cargo fmt -- --check
cargo clippy --frozen --all-targets -- -D warnings
cargo test --frozen --test relay
cargo build --frozen --example relay
exe="$CARGO_TARGET_DIR/debug/examples/relay"
env -i "$exe" >actual
cat actual
grep -Fxq '已核对。内存收件一次，未连网。' actual
if env -i "$exe" >/dev/full 2>write-error; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' write-error
cat >tests/forbidden.rs <<'RS'
use loushang::production;
fn bypass(ticket: loushang::apphost::history::Ticket) { drop(ticket.0) }
RS
if cargo check --frozen --test forbidden 2>forbidden.log; then exit 1; else test "$?" = 101; fi
grep 'error\[E0432\].*loushang::production' forbidden.log
grep 'error\[E0616\].*Ticket' forbidden.log

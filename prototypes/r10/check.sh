#!/bin/sh
# 在仓库根执行。临时目录留作核对依据。
set -eu
base=700882d6dbf2976f82cc960f82e621a5db69bf79
umask 077
work=$(mktemp -d "${TMPDIR:-/tmp}/relay.XXXXXXXX")
work=$(cd "$work" && pwd -P)
echo "$work"
mkdir "$work/sdk"
git archive "$base" examples/attempt_guard/permit.rs src/ai src/apphost/selection.rs src/apphost/selection data/route.json data/lab.json data/models.json Cargo.toml Cargo.lock > "$work/source.tar"
tar -xf "$work/source.tar" -C "$work/sdk"
cp -R prototypes/r10/host prototypes/r10/client "$work/"
cd "$work"
cp sdk/examples/attempt_guard/permit.rs host/src/permit.rs
printf '#![forbid(unsafe_code)]\npub mod ai;\npub mod apphost;\n' > sdk/src/lib.rs
printf "pub mod selection;\n" > sdk/src/apphost/mod.rs
# 同基准 scripts/check-sdk.sh 的 AI 白名单，保留锁中相同版本、来源和校验和。
mv sdk/Cargo.toml original.toml
sed -n '1,9p; /^\(serde\|serde_json\|url\|async-trait\|jsonschema\|tokio\|tokio-util\|uuid\|base64\|reqwest\) =/ {
    /test-util/d
    s/, "process"//
    s/, "signal"//
    p
}' original.toml > sdk/Cargo.toml
target="${R10_TARGET:-$work/target}"
export CARGO_TARGET_DIR="$target" CARGO_BUILD_BUILD_DIR="$target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=4
for part in host client; do
    cp sdk/Cargo.lock "$part/"
    cargo metadata --offline --format-version 1 --filter-platform "$(rustc -vV | sed -n 's/^host: //p')" --manifest-path "$part/Cargo.toml" >/dev/null
done
python3 - <<'PY'
import tomllib
def packages(part):
    with open(part + "/Cargo.lock", "rb") as f:
        return {(p["name"],p["version"],p.get("source"),p.get("checksum")) for p in tomllib.load(f)["package"]}
for part in ("host","client"):
    extra = packages(part) - packages("sdk")
    local = {("relay","0.1.0",None,None)}
    if part == "client":
        local.add(("reviewer","0.1.0",None,None))
    if extra != local:
        raise SystemExit("依赖与基准锁不符")
    print(part, len(packages(part)), "项已核对")
PY
for part in host client; do
    cargo fmt --manifest-path "$part/Cargo.toml" -- --check
    cargo clippy --manifest-path "$part/Cargo.toml" --frozen --all-targets -- -D warnings
done
cd client
cargo test --frozen --test relay
cargo run --frozen --example relay
cat >tests/forbidden.rs <<'RS'
use loushang::production;
fn bypass(ticket: relay::Ticket) { drop(ticket.0) }
RS
if cargo check --frozen --test forbidden >../forbidden.log 2>&1; then exit 1; fi
grep 'error\[E0432\].*loushang::production' ../forbidden.log
grep 'error\[E0616\].*Ticket' ../forbidden.log

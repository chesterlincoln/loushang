#!/bin/sh
set -eu
sdk=harness
. ./scripts/check-sdk.sh
p="$root/prototypes/r22"
cp "$p/site.rs" .
cp "$p/examples/route.rs" examples/
cp "$p/tests/contract.rs" tests/
cd ../src/harness
cp "$p/map.rs" discovery/
mkdir -p storage/discovery/create
cp "$p/room.rs" storage/discovery/create/
echo "mod room;" >> storage/discovery/create.rs
printf '\nmod map;\npub use map::Branch;\n' >>discovery.rs
sed -i 's/^    fn recheck(/    pub(super) fn recheck(/' discovery/recall.rs
sed -i '/^    title: Option<String>,$/a\    pub(in crate::harness) lineage: Vec<(String, u64, u64)>,
/^            title: s.title()/a\            lineage: s.ancestry().iter().map(|a| (a.session().to_owned(), a.revision(), a.entries().len() as u64)).collect(),
' storage/discovery.rs
cd ../../client
cargo clippy --frozen --test contract --example route -- -D warnings
cargo test --frozen --test contract
cargo build --frozen --example route
exe="$CARGO_TARGET_DIR/debug/examples/route"
env -i TMPDIR="$PWD" "$exe" > receipt
cat receipt
echo 'draft → alternative，从原来的 2 条中复制 1 条，尚未接管' | diff -u - receipt
if env -i TMPDIR="$PWD" "$exe" >/dev/full 2> full; then exit 1; else test "$?" = 1; fi
grep -F 'code: 28' full
echo 'use loushang::apphost; fn main() {}' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2> fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

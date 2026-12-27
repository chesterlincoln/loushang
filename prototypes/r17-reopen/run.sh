#!/bin/sh
# 从 1103c1abe 的仓库根运行，在独立副本对照新旧契约。
set -eu
out=$(mktemp -d /tmp/roots-reopen.XXXXXXXX)
echo "$out"
export CARGO_TARGET_DIR="$out/target" CARGO_BUILD_BUILD_DIR="$out/target"
mkdir -p "$out/sdk/src" "$out/examples" "$out/tests"
cp -R src/hosting "$out/sdk/src/"
printf 'pub mod hosting;\n' > "$out/sdk/src/lib.rs"
cp Cargo.lock "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|uuid|similar|flate2|rustix|tempfile|tokio-util) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["sync","macros"] }' >> "$out/sdk/Cargo.toml"
cat > "$out/Cargo.toml" <<'TOML'
[package]
name = "revisit"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
TOML
source_dir=$(pwd)/prototypes/r17-reopen
cp "$source_dir/path_only.rs" "$out/examples/"
cd "$out"
cargo build --offline --quiet --example path_only
mkdir -m 700 state repo
printf first > repo/note
seen=$(target/debug/examples/path_only)
test "$seen" = first
mv repo old
mkdir repo
printf replacement > repo/note
seen=$(target/debug/examples/path_only)
test "$seen" = replacement
echo "path only: reopened replacement as original"
cp "$source_dir/registration.rs" tests/
cp "$source_dir/reopen_project.rs" examples/
if cargo check --offline --example reopen_project > red.log 2>&1; then exit 1; fi
grep 'no method named .*registration_stamp' red.log
grep '^error.*E0599.*reopen.*WorkspaceRoots' red.log
mkdir -p sdk/src/hosting/workspace/roots
cp "$source_dir/mock.rs" sdk/src/hosting/workspace/roots/
printf '\nmod mock;\n' >> sdk/src/hosting/workspace/roots.rs
cargo test --quiet --offline --test registration
cargo build --quiet --offline --example reopen_project
app=target/debug/examples/reopen_project
"$app" register repo state > registration
test -s registration
"$app" reopen repo state < registration
mv repo second
mv old repo
if "$app" reopen repo state < registration >out.log 2>err.log; then exit 1; fi
test ! -s out.log
grep '^Error: Conflict$' err.log
echo "different process: replacement refused"

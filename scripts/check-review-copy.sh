#!/bin/sh
set -eu
umask 077
out=$(mktemp -d "${TMPDIR:-/tmp}/r36b.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src" "$out/tests" "$out/examples"
cp -R src/hosting "$out/sdk/src/"
cp Cargo.lock "$out/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|getrandom|uuid|similar|flate2|nix|rustix|tempfile|tokio-util) =/p' Cargo.toml > "$out/sdk/Cargo.toml"
echo 'tokio = { version = "1", features = ["rt","sync","macros","time"] }' >> "$out/sdk/Cargo.toml"
printf '%s\n' '#![forbid(unsafe_code)]' 'pub mod hosting;' > "$out/sdk/src/lib.rs"
cat > "$out/Cargo.toml" <<'TOML'
[workspace]
members = ["sdk"]
default-members = ["."]
[package]
name = "reader"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
TOML
cp tests/review_copy.rs "$out/tests/"
cp examples/review_copy.rs "$out/examples/"
cd "$out"
export CARGO_TARGET_DIR="$out/target" CARGO_BUILD_BUILD_DIR="$out/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo test --offline --test review_copy
cargo test --frozen -p loushang --lib -- workspace::edit:: copy_rejects_incomplete
cargo build -q --frozen --example review_copy
exe=target/debug/examples/review_copy
env -i TMPDIR="$out" "$exe" > draft 2> notice
printf '12 books\n' | cmp - draft
cat notice draft
grep -xq '原件已变，未写回项目。' notice
grep -xq '仅供对照，请重新核对。' notice
if env -i TMPDIR="$out" "$exe" > /dev/full 2> failure; then exit 1; fi
grep -x '副本输出未确认。请核查残件，勿自动重送。' failure
grep -F 'code: 28' failure
echo 'use loushang::harness;' > tests/wrong.rs
if cargo check --frozen --test wrong 2> wrong; then exit 1; else test "$?" = 101; fi
grep -F 'unresolved import `loushang::harness`' wrong
mv tests/wrong.rs rejected.rs
if env -i TMPDIR="$out" "$exe" > candidate 2> /dev/full; then exit 1; fi
test ! -s candidate

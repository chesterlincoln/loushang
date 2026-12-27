#!/bin/sh
# Run from the Rust repository. Keep the isolated SDK for inspection.
set -eu
umask 077
src=$(cd "$(dirname "$0")" && pwd -P)
out=$(mktemp -d "${TMPDIR:-/tmp}/r36b.XXXXXXXX")
out=$(cd "$out" && pwd -P)
echo "$out"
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
sha2 = "0.10"
tokio = { version = "1", features = ["rt","macros"] }
TOML
cp tests/save.rs "$out/tests/"
cd "$out"
export CARGO_TARGET_DIR="$out/target" CARGO_BUILD_BUILD_DIR="$out/target"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
cargo test --frozen -p loushang --lib -- --nocapture \
    document_remaining_uncooperative_gap independent_process_occupies_name_after_last_check \
    root_stat_on_create create_faults_do_not_extend_or_revive_a_grant
cargo test --frozen --test save two_open_sessions_with_equal_or_distinct_targets
rustfmt --check --edition 2024 "$src"/*.rs
cp "$src/contract.rs" tests/
cp "$src/review_copy.rs" examples/
cat "$src/copy.rs" >> sdk/src/hosting/workspace/edit.rs
cat "$src/late.rs" >> sdk/src/hosting/workspace/edit/tests.rs
cargo clippy -q --frozen -p loushang --lib --tests -- -D warnings
cargo clippy -q --frozen --test contract --example review_copy -- -D warnings
cargo test --frozen -p loushang --lib copy_only_preserves_a_late_editor_save > late.log
grep -F 'copy_only_preserves_a_late_editor_save ... ok' late.log
cargo test --frozen --test contract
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

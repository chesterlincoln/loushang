#!/bin/sh
# 在已确认可使用私有命名空间的 Linux 主机单独验证 Hosting SDK。
set -eu
umask 077
root=$(pwd -P)
python3 - <<'PY'
import hashlib, pathlib, platform, re, sys
if platform.system() != 'Linux' or platform.machine() != 'x86_64':
    sys.exit("检查命令需要 Linux x86_64")
source = pathlib.Path("src/hosting/isolation/process.rs").read_text()
profile = re.findall(r'"(/usr/bin/[a-z]+)",\s*"([0-9a-f]{64})"',source)
if len(profile) != 3:
    sys.exit("无法读取受信启动程序清单")
for name, expected in profile:
    try:
        digest = hashlib.sha256(pathlib.Path(name).read_bytes()).hexdigest()
    except OSError:
        sys.exit(f"无法读取受信启动程序 {name}")
    print(name, digest)
    if digest != expected:
        sys.exit(f"{name} 与审定版本不符。暂停检查并按 Hosting 15 复核，勿关闭隔离。")
PY
out=$(mktemp -d "${TMPDIR:-/tmp}/proof.XXXXXXXX")
out=$(cd "$out" && pwd -P)
trap 'cd "$root" && rm -rf -- "$out"' EXIT
mkdir -p "$out/sdk/src"
cp -R src/hosting "$out/sdk/src/"
cp Cargo.toml "$out/sdk/"
cp Cargo.lock "$out/"
mkdir "$out/tests" "$out/examples"
cp tests/command_start.rs "$out/tests/"
cp examples/command_start.rs "$out/examples/"
sed -En '1,/^\[dependencies\]/p; /^\[features\]/q; /^(sha1|sha2|getrandom|uuid|similar|flate2|nix|rustix|tempfile|tokio-util) =/p' "$out/sdk/Cargo.toml" > "$out/trimmed"
echo 'tokio = { version = "1", features = ["rt","sync","macros","time"] }' >>"$out/trimmed"
mv "$out/trimmed" "$out/sdk/Cargo.toml"
printf '%s\n' '#![forbid(unsafe_code)]' 'pub mod hosting;' >"$out/sdk/src/lib.rs"
cat > "$out/Cargo.toml" <<'TOML'
[workspace]
members = ["sdk"]
default-members = ["."]

[package]
name = "proof"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
tempfile = "3"
tokio = { version = "1", features = ["rt","time","macros"] }
TOML
cd "$out"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target/hosting-launch}"
export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo tree --offline -e normal > dependencies
python3 - "$root/Cargo.lock" <<'PY'
import hashlib, pathlib, sys, tomllib
def packages(path):
    return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
            for p in tomllib.loads(pathlib.Path(path).read_text())["package"]}
current = packages("Cargo.lock")
if current - packages(sys.argv[1]) != {("proof","0.0.0",None,None)}:
    sys.exit("独立依赖偏离主锁")
print("主锁子集与本地消费者共", len(current), "项", hashlib.sha256(pathlib.Path("Cargo.lock").read_bytes()).hexdigest())
PY
cargo clippy --frozen --all-targets -- -D warnings
cargo clippy --frozen -p loushang --lib -- -D warnings
cargo test --frozen --tests --no-run
timeout 40s cargo test --frozen --tests
cargo build --frozen --example command_start
timeout 30s "$CARGO_TARGET_DIR/debug/examples/command_start" > demo
cat demo
grep -q "^LaunchFailed(NotFound)" demo
grep -q "^Exited(1)" demo
grep -q "^Exited(0)" demo
echo 'use loushang::harness; fn main(){}' > examples/rejected.rs
if cargo check --frozen --example rejected 2> rejection; then exit 1; else test "$?" = 101; fi
grep -q 'error\[E0432\]: unresolved import `loushang::harness`' rejection
echo '误引 loushang::harness 被拒绝 (E0432)'

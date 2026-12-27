#!/bin/sh
set -eu
umask 077
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=3
sdk=harness
. ./scripts/check-sdk.sh
# 仅下游装配 R09。隔离库只含 Harness 及其允许的依赖。
cp -R "$root/src/apphost/selection.rs" "$root/src/apphost/selection" src/
printf 'pub use loushang::ai;\npub mod selection;\n' > src/lib.rs
cp "$root/tests/first_admission.rs" tests/
sed 's/loushang::apphost::selection/tool_consumer::selection/' "$root/examples/first_admission.rs" > examples/first_admission.rs
cargo clippy --frozen --test first_admission --example first_admission -- -D warnings
cargo test --frozen --test first_admission
cargo build --frozen --example first_admission
exe="$CARGO_TARGET_DIR/debug/examples/first_admission"
denied() {
    message=$1
    shift
    if env -i "$exe" "$@" > actual 2> error; then exit 1; else test "$?" = 1; fi
    test ! -s actual
    printf 'Error: "%s"\n' "$message" | diff -u - error
    cat error
}
pending='受理待核实，请保留原操作号，勿重发'
for account in Blue Gold; do
    other=Blue
    if [ "$account" = Blue ]; then other=Gold; fi
    mkdir -p "$account/sessions"
    (
        cd "$account"
        printf 'allowed' > reader
        printf %s "$account" > default
        env -i "$exe" cancel send-7 "$account"
        test "$(find . ! -path . ! -path ./default ! -path ./reader ! -path ./sessions)" = ""
        env -i "$exe" submit send-7 > reply
        test ! -s reply
        sha256sum intent receipt receipt.record sessions/* > before
        printf %s "$other" > default
        echo "原账号 $account，当前默认 $other"
        env -i "$exe" query send-7 > actual
        printf 'send-7 已受理，账号 %s，第 1 条\n未调用模型。无需重新发送。\n' "$account" | diff -u - actual
        cat actual
        env -i "$exe" submit send-7 "$account" > replay
        diff -u actual replay
        denied '操作号不符' query send-8
        denied '同号参数冲突' submit send-7
        denied '同号参数冲突' submit send-7 "$other"
        printf 'revoked' > reader
        denied '无权访问' query send-7
        denied '无权访问' query send-8
        denied '无权访问' submit send-7 "$other"
        printf 'allowed' > reader
        if env -i "$exe" query send-7 >/dev/full 2>error; then exit 1; else test "$?" = 1; fi
        grep -F 'code: 28' error
        test receipt -ef receipt.record
        mv receipt saved
        denied "$pending" query send-7
        denied "$pending" submit send-7 "$account"
        mv saved receipt
        mv intent saved
        denied "$pending" query send-7
        denied "$pending" submit send-7 "$account"
        test ! -e intent
        mv saved intent
        sha256sum intent receipt receipt.record sessions/* | diff -u before -
    )
done
# 单槽意图丢失。仅余原件、入口或会话占位，查询和换账号提交均不得改变现场。
for residue in receipt.record receipt sessions/session-7.lock; do
    (
        dir="left-${residue##*/}"
        mkdir -p "$dir/sessions"
        cp Blue/reader "$dir/"
        cp "Blue/$residue" "$dir/$residue"
        cd "$dir"
        snapshot() {
            find . ! -name actual ! -name error -type f -exec sha256sum {} + | sort
        }
        before=$(snapshot)
        denied "$pending" query send-7
        test "$before" = "$(snapshot)"
        denied "$pending" submit send-7 Gold
        test "$before" = "$(snapshot)"
    )
done
# 无法核实的占位不当作新申请。两种查询均只交付待核提示。
mkdir -p uncertain/sessions
cp Blue/reader uncertain/
(
    cd uncertain
    ln -s intent intent
    denied "$pending" query send-7
    denied "$pending" submit send-7 Blue
    test "$(readlink intent)" = intent
    test -z "$(find sessions -mindepth 1)"
    test ! -e receipt
    test ! -e receipt.record
)
# 两边历史相同。进度匹配也不能冒认其他账号的独立回执。
mkdir swapped
cp -R Blue/sessions Blue/reader Blue/intent Gold/receipt swapped/
(
    cd swapped
    sha256sum intent receipt sessions/* > before
    denied "$pending" query send-7
    denied "$pending" submit send-7 Blue
    sha256sum intent receipt sessions/* | diff -u before -
)
# FIFO 的写端仅在宿主已打开读端后返回。先撤权，再放行原先阻塞的读取。
timeout 15s env -i python3 -I -B - "$exe" <<'REVOKE'
import os, shutil, subprocess, sys
from pathlib import Path
exe = sys.argv[1]
for label, command, slot, source, body in [
    ("empty", "submit", "empty", "default", b"Blue"),
    ("occupied", "submit", "occupied", "default", b"Blue"),
    ("repeat", "submit", "full", "default", b"Blue"),
    ("cancel", "cancel", "empty", "default", b"Blue"),
    ("invalid", "cancel", "empty", "default", b"bad"),
    ("conflict", "submit", "full", "intent", None),
    ("lookup", "query", "full", "receipt", None),
]:
    root = Path("pause-" + label)
    root.mkdir()
    if slot == "empty":
        (root / "sessions").mkdir()
    else:
        shutil.copytree("Blue/sessions", root / "sessions")
        shutil.copy("Blue/receipt", root)
    if slot == "full":
        shutil.copy("Blue/intent", root)
    if source == "intent":
        (root / "default").write_bytes(b"Gold")
    pipe = root / source
    if pipe.exists():
        body = pipe.read_bytes() if body is None else body
        pipe.rename(root / "stored")
    os.mkfifo(pipe)
    reader = root / "reader"
    reader.write_bytes(b"allowed")
    def snapshot():
        return {p: p.read_bytes() for p in root.rglob("*") if p.is_file() and p != reader}
    before = snapshot()
    with subprocess.Popen([exe, command, "send-7"], cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as p:
        with pipe.open("wb") as writer:
            reader.write_bytes(b"revoked")
            writer.write(body)
        out, err = p.communicate(timeout=3)
    print(label, command, source, p.returncode, out, err.decode().strip())
    expected = (1, b'', 'Error: "无权访问"\n'.encode())
    assert (p.returncode, out, err) == expected
    if label == "empty":
        # 读权已撤销，默认配置的 FIFO 不再有写端。误读会阻塞并触发超时。
        blocked = subprocess.run([exe, command, "send-7"], cwd=root, capture_output=True, timeout=3)
        assert (blocked.returncode, blocked.stdout, blocked.stderr) == expected
        print("已撤权请求未等待默认配置")
    assert snapshot() == before
REVOKE
printf 'use loushang::apphost; fn main() {}\n' > examples/forbidden.rs
if cargo check --frozen --example forbidden 2>fail; then exit 1; fi
grep -F 'unresolved import `loushang::apphost`' fail

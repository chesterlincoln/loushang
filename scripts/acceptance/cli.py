"""Exercise the actual CLI on a fresh synthetic repository, optionally with one real MCP server."""

from pathlib import Path
import argparse
import sys
import json
import subprocess
import tempfile
import pexpect
import difflib

parser = argparse.ArgumentParser()
parser.add_argument("mode", choices=["exercise", "deepseek", "kimi"])
parser.add_argument("--binary", default="target/debug/loushang")
args = parser.parse_args()
binary = str(Path(args.binary).resolve())
home = Path(tempfile.mkdtemp(prefix="loushang-" + args.mode + "-"))
print("Evidence", home, flush=True)
root = home / "project"
state = home / "state"
subprocess.run([binary, "sample", "--root", root], check=True)
src = root / "addition.py"
test = root / "test_addition.py"
original = src.read_text()
expected = test.read_bytes()
command = ["cli", "--state", str(state), "--root", str(root)]
if args.mode == "exercise":
    command += ["--exercise"]
else:
    profile = home / "mcp.json"
    subprocess.run(
        [
            sys.executable,
            Path(__file__).resolve().parents[1] / "mcp_profile.py",
            args.mode,
            profile,
        ],
        check=True,
    )
    settings = json.loads(profile.read_text())
    command += [
        "--mcp",
        str(profile),
        "--read",
        "test_addition.py",
        "--edit",
        "addition.py",
        "--check",
        "/usr/bin/python3",
        "-B",
        "test_addition.py",
    ]


def run():
    return pexpect.spawn(
        binary, command, encoding="utf8", timeout=400, echo=False, cwd=str(home)
    )


def close(child):
    child.sendline(":quit")
    child.expect(pexpect.EOF)
    child.close()
    return child.exitstatus


with (home / "terminal.txt").open("w") as log:
    c = run()
    c.logfile_read = log
    c.expect("输入任务")
    if args.mode != "exercise":
        assert "MCP " + args.mode + "/ask_" + args.mode in c.before
        assert settings["model"] in c.before
    if args.mode == "exercise":
        c.sendline("慢响应")
        c.expect("处理中")
        c.sendline(":cancel")
        c.expect("已停止")
        c.sendline("断开")
        c.expect(r"核对提案 #(\d+)")
        expired = c.match.group(1)
        c.sendeof()
        c.expect(pexpect.EOF)
        c.close()
        assert c.exitstatus == 1 and src.read_text() == original
        c = run()
        c.logfile_read = log
        c.expect("输入任务")
        c.sendline(":yes " + expired)
        c.expect("操作未受理")
    c.sendline(
        "修复 addition.py 中的加法。先读取两个授权文件，用 verify 复现失败，再用 write 仅修正减号为加号。为测试审批我会拒绝首次写入，收到拒绝后请用新的工具调用 ID 再申请一次相同的修改。我批准后请 verify 复测，最后总结。"
    )
    refused = False
    checks = 0
    for _ in range(10):
        which = c.expect(
            [
                r"核对提案 #(\d+) 后输入",
                "修复已验证",
                "未完成 · ",
                "请检查模型凭证",
                "本轮已结束",
            ]
        )
        log.flush()
        if which != 0:
            if which == 4:
                c.expect("修复已验证", timeout=3)
            break
        item = c.match.group(1)
        proposal = c.before.split("#" + item + " 请核对")[-1]
        if "只替换 addition.py" in proposal:
            if not refused:
                assert src.read_text() == original
                c.sendline(":no " + item)
                c.expect("已拒绝")
                assert src.read_text() == original
                refused_preview = proposal.strip()
                refused = True
                print("write declined; unchanged", flush=True)
            else:
                assert checks > 0 and "+    return a + b" in proposal
                assert proposal.strip() == refused_preview
                assert src.read_text() == original
                c.sendline(":yes " + item)
                print("write approved", flush=True)
        else:
            assert "只读验证" in proposal and "test_addition.py" in proposal
            checks += 1
            c.sendline(":yes " + item)
            print("verify approved", checks, flush=True)
    rc = close(c)
    print("exit", rc, flush=True)
    if rc != 0:
        raise SystemExit(f"{args.mode} 任务未完成，详见 {home}/terminal.txt")
    assert checks >= 2 and refused
    log.flush()
    if args.mode != "exercise":
        record = (home / "terminal.txt").read_text()
        assert (
            record.count("MCP " + args.mode + "/ask_" + args.mode + " · 提议 read") == 2
        )
        assert (
            "读取  def add(a, b)" in record
            and "读取  from addition import add" in record
        )
        assert record.count("执行结果  已写入") == 1
        assert record.count("审批  已拒绝") == 1
        assert (
            record.index("AssertionError: expected 5")
            < record.index("审批  已拒绝")
            < record.index("执行结果  已写入")
            < record.index("2 checks passed")
        )
        assert "AssertionError: expected 5" in record and "2 checks passed" in record
    snapshot = {path.name: path.read_bytes() for path in state.glob("*.json")}
    assert snapshot
    c = run()
    c.logfile_read = log
    c.expect("修复已验证", timeout=10)
    assert close(c) == 0
    assert snapshot == {path.name: path.read_bytes() for path in state.glob("*.json")}
assert test.read_bytes() == expected
assert src.read_text() == original.replace("a - b", "a + b")
diff = "".join(
    difflib.unified_diff(
        original.splitlines(True),
        src.read_text().splitlines(True),
        "a/addition.py",
        "b/addition.py",
    )
)
(home / "change.diff").write_text(diff)
print(diff)
print("PASS", args.mode)

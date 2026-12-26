"""Exercise the actual CLI on a fresh synthetic repository, optionally with one real provider."""

from pathlib import Path
import argparse
import re
from check import verify, verify_reproposal
from progress import progress
import subprocess
import tempfile
import pexpect
import difflib

if not __debug__:
    raise SystemExit("验收需要启用断言，请去掉 -O")
parser = argparse.ArgumentParser(
    allow_abbrev=False, description="exercise 离线。live 使用授权模型，可能计费。"
)
parser.add_argument("mode", choices=["exercise", "live"])
parser.add_argument("--binary", default="target/debug/loushang")
parser.add_argument("--model", action="append", metavar="PROVIDER:ENDPOINT:MODEL")
args = parser.parse_args()
if args.mode == "exercise":
    if args.model:
        parser.error("练习模式不允许指定模型")
elif (
    not args.model
    or len(args.model) != 1
    or not re.fullmatch(r"[\w.-]+(:[\w.-]+){2}", args.model[0], re.ASCII)
):
    parser.error(
        "live 需要且只接受一个 --model provider:endpoint:model，运行 loushang models 查看"
    )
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
    command += [
        "--model",
        args.model[0],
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
        binary, command, encoding="utf8", timeout=145, echo=False, cwd=str(home)
    )


def close(child):
    child.sendline(":quit")
    child.expect(pexpect.EOF)
    child.close()
    return child.exitstatus


with (home / "terminal.txt").open("w") as log:
    c = run()
    c.logfile_read = log
    if c.expect(["输入任务", pexpect.EOF, pexpect.TIMEOUT], timeout=10):
        c.close(force=True)
        raise SystemExit(f"启动失败，请检查模型 ID、授权和 {home}/terminal.txt")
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
    refused = None
    approved = None
    checks = 0
    answered = 0
    while True:
        item, result = progress(c, answered)
        log.flush()
        if item is None:
            break
        answered += 1
        proposal = c.before.split("#" + item + " 请核对")[-1]
        if "只替换 addition.py" in proposal:
            if not refused:
                assert src.read_text() == original
                c.sendline(":no " + item)
                c.expect("已拒绝")
                assert src.read_text() == original
                refused = item
                print("write declined; unchanged", flush=True)
            else:
                assert item != refused
                assert not approved and checks > 0 and src.read_text() == original
                assert (
                    "-    return a - b" in proposal and "+    return a + b" in proposal
                )
                approved = item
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
    assert checks >= 2 and refused and approved
    log.flush()
    first = (home / "terminal.txt").read_text()
    if args.mode == "live":
        assert f"模型  {args.model[0]} · " in first
        assert "读取  def add(a, b):" in first
        assert "读取  from addition import add" in first
    before = first.index("未通过  Failed")
    denied = first.index("审批  已拒绝", before)
    write = first.index("执行结果  已写入", denied)
    first.index("执行结果  Passed\nstdout\n2 checks passed", write)
    snapshot = {p.name: p.read_bytes() for p in state.glob("*.json")}
    verify_reproposal(snapshot, refused, approved)
    c = run()
    c.logfile_read = log
    c.expect_exact("就绪  " + result + " · 输入任务", timeout=10)
    assert close(c) == 0
assert snapshot == {p.name: p.read_bytes() for p in state.glob("*.json")}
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
verify(root)
print("PASS", args.mode)

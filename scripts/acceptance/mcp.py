"""Exercise the installed CLI with a real stdio fixture and no network credentials."""

from pathlib import Path
import argparse
import json
import subprocess
import sys
import tempfile
import time

import pexpect

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "prototypes/mcp"))
from example import profile  # noqa: E402

parser = argparse.ArgumentParser()
parser.add_argument("--binary", default="target/debug/loushang")
binary = str(Path(parser.parse_args().binary).resolve())
env = {
    "LAB_API_KEY": "lab-fixture-123",
    "OTHER_SECRET": "never-forward",
    "LANG": "C.UTF-8",
}

with tempfile.TemporaryDirectory() as directory:
    d = Path(directory)
    root = d / "workspace"
    root.mkdir()
    source = root / "input"
    source.write_text("unchanged")
    (d / "outside").write_text("untouched")
    conf = profile(d)

    def args(session):
        return [
            "cli",
            "--mcp",
            str(conf),
            "--root",
            str(root),
            "--state",
            str(d / "state"),
            "--session",
            session,
            "--read",
            "input",
            "--check",
            "/usr/bin/true",
        ]

    def launch(session):
        proc = pexpect.spawn(
            binary, args(session), env=env, timeout=12, encoding="utf-8", echo=False
        )
        proc.expect_exact("MCP lab/ask · demo")
        proc.expect_exact("输入任务")
        proc.sendline("复现错误")
        return proc

    def finish(proc, code):
        proc.sendline(":quit")
        proc.expect(pexpect.EOF)
        proc.close()
        assert proc.exitstatus == code and source.read_text() == "unchanged"

    def reject(session, variables=env, extra=()):
        result = subprocess.run(
            [binary, *extra, *args(session)],
            env=variables,
            capture_output=True,
            stdin=subprocess.DEVNULL,
            timeout=5,
        )
        assert result.returncode == 2 and b"never-forward" not in result.stderr

    reject("missing", {})
    reject("mixed", extra=["--exercise"])
    reject("mixed", extra=["--model", "deepseek:deepseek-v4-pro"])
    conf.chmod(0o644)
    reject("perms")
    conf.chmod(0o600)
    c = launch("first")
    c.expect(r"核对提案 #(\d+) 后输入")
    number = c.match.group(1)
    c.sendline(":yes 999")
    c.expect_exact("操作未受理")
    c.sendline(":no " + number)
    c.expect_exact("已收到拒绝，本轮不再提议。")
    c.expect_exact("本轮已结束")
    finish(c, 0)
    print(
        "PASS profile, missing key, exclusive selection, stale decision, refusal, follow-up"
    )
    p = json.loads(conf.read_text())
    p["tool"] = "other"
    conf.write_text(json.dumps(p))
    reject("first")
    for mode in [
        "error",
        "many",
        "wrong",
        "oversize",
        "echo",
        "mixed",
        "invalid",
        "unknown",
        "identity",
        "schema",
        "escape",
    ]:
        profile(d, mode)
        c = launch(mode)
        if mode == "escape":
            c.expect_exact("拒绝  denied")
            c.expect_exact("本轮已结束")
            assert (d / "outside").read_text() == "untouched"
        else:
            c.expect_exact("未完成 · Failed(Model(")
        assert "请核对" not in c.before and "never-forward" not in c.before
        assert env["LAB_API_KEY"] not in c.before
        finish(c, 0 if mode == "escape" else 1)
        assert not (d / "leaked").exists()
    print(
        "PASS changed binding, protocol/size errors, tool signature, workspace limits"
    )
    profile(d, "slow")
    c = launch("slow")
    for _ in range(100):
        if (d / "pid").is_file() and (d / "pid").read_text().strip():
            break
        time.sleep(0.03)
    pid = int((d / "pid").read_text())
    c.sendline(":cancel")
    c.expect_exact("已停止")
    for _ in range(100):
        if not Path(f"/proc/{pid}").exists():
            break
        time.sleep(0.03)
    assert not Path(f"/proc/{pid}").exists()
    finish(c, 1)
    print("PASS cancelled call reaped")

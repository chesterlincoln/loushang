"""Offline contract for the acceptance driver. Run with an optional driver path."""

import contextlib
import io
import os
from pathlib import Path
import runpy
import check
import sys
import tempfile
from unittest.mock import patch


class Requested(Exception):
    pass


def probe(driver, args):
    with (
        tempfile.TemporaryDirectory() as d,
        patch.dict(os.environ, {}, clear=True),
        patch.object(sys, "argv", [driver, *args]),
        patch("subprocess.run"),
        patch("tempfile.mkdtemp", return_value=d),
        patch("pexpect.spawn", side_effect=Requested) as launch,
        contextlib.redirect_stderr(io.StringIO()),
        contextlib.redirect_stdout(io.StringIO()),
    ):
        root = Path(d) / "project"
        root.mkdir()
        (root / "addition.py").write_bytes(check.broken)
        (root / "test_addition.py").write_bytes(check.test)
        try:
            runpy.run_path(driver, run_name="__main__", init_globals={"launch": launch})
        except Requested:
            return [x.replace(d, "<tmp>") for x in launch.call_args.args[1]]
        except SystemExit as e:
            assert e.code == 2 and not launch.called
            return None
        raise AssertionError("driver did not launch or reject")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("请去掉 -O")
    driver = (
        sys.argv[1] if len(sys.argv) > 1 else str(Path(__file__).with_name("cli.py"))
    )
    for invalid in [
        [],
        ["live"],
        ["deepseek"],
        ["moonshot"],
        ["live", "--model", "p:e:m", "--model", "p:e:n"],
        ["live", "--model", "p:e:中"],
        ["live", "--model", "p:m"],
        ["live", "--model", "p::m"],
        ["exercise", "--model", "p:e:m"],
        ["live", "--model", "p:e:m/extra"],
    ]:
        assert probe(driver, invalid) is None
    offline = probe(driver, ["exercise"])
    assert "--exercise" in offline and "--model" not in offline
    for model in ["lab:west:writer", "other:api-2:code_1.0"]:
        call = probe(driver, ["live", "--model", model])
        assert call[0] == "cli" and "--exercise" not in call
        assert call.count("--model") == 1 and call[call.index("--model") + 1] == model
        if len(sys.argv) == 1:
            assert call == [
                "cli",
                "--state",
                "<tmp>/state",
                "--root",
                "<tmp>/project",
                "--model",
                model,
                "--read",
                "test_addition.py",
                "--edit",
                "addition.py",
                "--check",
                "/usr/bin/python3",
                "-B",
                "test_addition.py",
            ]
    print("PASS selection (offline)")

    import pexpect
    from progress import progress

    # A tiny local process prints terminal lines and exits successfully even on failures.
    def status(lines, answered=0):
        child = pexpect.spawn(
            sys.executable,
            ["-c", "import sys;print(sys.argv[1])", "\n" + lines],
            encoding="utf8",
            timeout=3,
        )
        try:
            return progress(child, answered)
        finally:
            child.close(force=True)

    proposal = "请核对本次操作   · 核对提案 #7 后输入"
    verified = "修复已验证 · 基线 #8 · 复测 #19"
    assert status(proposal, 9) == ("7", None)
    assert status(
        "#21 结束  Complete\n\n本轮已结束  " + verified + " · 输入任务", 10
    ) == (None, verified)
    for line in [
        "未完成 · Budget",
        "请检查模型凭证并重新启动",
        "已停止  ",
        "本轮已结束  ",
        verified,
        proposal,
    ]:
        try:
            status(line, 10)
        except SystemExit as failure:
            assert failure.code
        else:
            raise AssertionError(line)
    print("PASS terminal status and proposal cap")

    import json
    from copy import deepcopy

    def record(call):
        return {"Propose": {"call": call, "summary": "repair.v1 · write\nchange"}}

    old, new = ("1" * 64 + "." + "a" * 64, "2" * 64 + "." + "a" * 64)
    events = [
        record(old),
        {"Decide": {"proposal": 1, "approve": False}},
        record(new),
        {"Decide": {"proposal": 3, "approve": True}},
        {"Result": {"call": new, "failed": False}},
    ]

    def audit(events):
        entries = [{"sequence": i, "action": e} for i, e in enumerate(events, 1)]
        raw = json.dumps({"format": 1, "entries": entries})
        check.verify_reproposal({"one": raw}, "1", "3")

    audit(events)
    for defect in [
        "same-call",
        "changed-preview",
        "changed-arguments",
        "replayed",
        "wrong-decision",
    ]:
        changed = deepcopy(events)
        proposal = changed[2]["Propose"]
        if defect == "same-call":
            proposal["call"] = changed[4]["Result"]["call"] = old
        elif defect == "changed-preview":
            proposal["summary"] += "!"
        elif defect == "changed-arguments":
            proposal["call"] = changed[4]["Result"]["call"] = new.replace("a", "b")
        elif defect == "replayed":
            changed.append(events[-1])
        else:
            changed[1]["Decide"]["approve"] = True
        try:
            audit(changed)
        except ValueError:
            continue
        raise AssertionError(defect)
    print("PASS rejects reused call, changed edit, duplicate result and wrong decision")

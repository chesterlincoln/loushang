"""Throwaway caller to check one round of the proposed text profile."""

import json
from pathlib import Path
import subprocess
import tempfile
from example import profile


def sample(p, question):
    def rpc(method, **kw):
        return json.dumps(dict(jsonrpc="2.0", method=method, **kw)) + "\n"

    messages = (
        rpc("initialize", id=1, params={"protocolVersion": "2025-06-18"})
        + rpc("notifications/initialized")
        + rpc("tools/list", id=2)
        + rpc(
            "tools/call",
            id=3,
            params={"name": p["tool"], "arguments": {"question": question}},
        )
    )
    output = subprocess.check_output(
        [p["command"], *p["args"]],
        cwd=p["cwd"],
        env={p["key_env"]: "lab-fixture-123"},
        input=messages,
        text=True,
        timeout=4,
    )
    replies = [json.loads(line) for line in output.splitlines()]
    assert [m["id"] for m in replies] == [1, 2, 3]
    r = replies[2]["result"]
    assert not r["isError"] and len(r["content"]) == 1
    return json.loads(r["content"][0]["text"])


with tempfile.TemporaryDirectory() as d:
    p = json.loads(profile(Path(d)).read_text())
    assert sample(p, "复现错误") == {"tool": "verify", "arguments": {}}
    assert sample(p, "工具结果：已拒绝") == {"answer": "已收到拒绝，本轮不再提议。"}
    for case in ["error", "many", "wrong"]:
        p["args"][-1] = case
        try:
            sample(p, "复现错误")
        except AssertionError:
            continue
        raise AssertionError(case)
    print("PASS proposal, rejection, errors, multiple blocks, response identity")

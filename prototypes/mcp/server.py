"""Offline fixture. Never touches the project or contacts a model."""
import json
import os
import sys
import time


def result(req, value):
    print(json.dumps({"jsonrpc": "2.0", "id": req["id"], "result": value}), flush=True)


def receive(method):
    req = json.loads(input())
    assert req["jsonrpc"] == "2.0" and req["method"] == method
    return req


mode = sys.argv[1]
assert os.getenv("LAB_API_KEY") == "lab" and "OTHER_SECRET" not in os.environ
hello = receive("initialize")
assert hello["params"]["protocolVersion"] == "2025-06-18"
result(hello, {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}},
               "serverInfo": {"name": "lab", "version": "1"}})
receive("notifications/initialized")
listing = receive("tools/list")
result(listing, {"tools": [{"name": "ask", "inputSchema": {"type": "object",
       "properties": {"question": {"type": "string"}}, "required": ["question"]}}]})
call = receive("tools/call")
assert call["params"]["name"] == "ask"
question = call["params"]["arguments"]["question"]
assert "OTHER_SECRET" not in question
if mode == "slow":
    with open("pid", "w") as f:
        print(os.getpid(), file=f)
    time.sleep(60)
if mode == "oversize":
    print("x" * 1048577, flush=True)
if mode == "wrong":
    call["id"] = -1
answer = {"tool": "verify", "arguments": {}}
if "拒绝" in question:
    answer = {"answer": "已收到拒绝，本轮不再提议。"}
if mode == "unknown":
    answer["tool"] = "shell"
if mode == "invalid":
    answer["arguments"] = {"command": "other"}
if mode == "mixed":
    answer["answer"] = "ok"
block = {"type": "text", "text": json.dumps(answer)}
result(call, {"content": [block] * (2 if mode == "many" else 1), "isError": mode == "error"})

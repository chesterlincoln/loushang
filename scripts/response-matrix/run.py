"""在独立下游工程运行。仓库根入口为 sh scripts/check-ai.sh --responses。"""

import json
from pathlib import Path
import select
import signal
import socket
import ssl
import subprocess
import sys
import tempfile

if not __debug__ or not sys.flags.isolated:
    raise RuntimeError("请使用 python3 -IBu run.py")
sys.path.insert(0, str(Path(__file__).resolve().parent))
from wire import apis, batch_cases, cases, cuts, dump, paused, response  # noqa: E402


def build():
    command = [
        "cargo",
        "build",
        "--frozen",
        "--message-format=json-render-diagnostics",
        "--test",
        "matrix",
        "--test",
        "attempts",
        "--example",
        "read",
    ]
    output = subprocess.check_output(command, text=True)
    binaries = {}
    for item in map(json.loads, output.splitlines()):
        if item["reason"] != "compiler-artifact" or not item["executable"]:
            continue
        target = item["target"]
        if target["kind"] in (["test"], ["example"]):
            assert target["name"] not in binaries
            binaries[target["name"]] = item["executable"]
    assert set(binaries) == {"matrix", "attempts", "read"}
    return binaries


def check_history(path, body):
    # Classify from the bytes actually received on the original /batch route.
    # A follow-up may contain either both pairs or just the surviving pair.
    rows = body["input" if path == "responses" else "messages"]
    if len(rows) == 1:
        return "batch"
    assert not body["stream"]
    if path == "chat/completions":
        _, assistant, *results = rows
        calls = assistant["tool_calls"]
    elif path == "responses":
        _, assistant, *tail = rows
        calls = [row for row in tail if row["type"] == "function_call"]
        results = tail[len(calls):]
        assert tail == calls + results
    else:
        _, assistant, user = rows
        calls = assistant["content"][1:]
        assert user["role"] == "user"
        results = user["content"]

    assert len(calls) in {1, 2}
    repaired = len(calls) == 1
    expected = [("a", "乙.md")] if repaired else [("z", "甲.md"), ("a", "乙.md")]
    for item, (key, file) in zip(calls, expected, strict=True):
        args = dict(file=file)
        if path == "chat/completions":
            assert item == dict(type="function", id=key, function=dict(name="read", arguments=dump(args)))
        elif path == "responses":
            assert item == dict(type="function_call", call_id=key, name="read", arguments=dump(args))
        else:
            assert item == dict(type="tool_use", id=key, name="read", input=args)
    for result, (key, _) in zip(results, reversed(expected), strict=True):
        content = "result-" + key
        if path == "chat/completions":
            assert result == dict(role="tool", tool_call_id=key, content=content)
        elif path == "responses":
            assert result == dict(type="function_call_output", call_id=key, output=content)
        else:
            assert result == dict(type="tool_result", tool_use_id=key, content=content, is_error=False)
    return "repaired" if repaired else "paired"


attempt_cases = {"once", "withdraw", "recover", "interrupted", "stopped"}


def attempt_response(prefix, path, case, ordinal):
    if case == "recover" and ordinal == 2:
        return response(prefix, path, "text", True)
    if case in {"once", "withdraw", "recover"}:
        return b"HTTP/1.1 503 Busy\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    # Truncate the HTTP body after visible text or hold it open beyond queue capacity.
    delta = dump(dict(choices=[dict(delta=dict(content="首"))]))
    payload = f"data: {delta}\r\n\r\n".encode() * (32 if case == "stopped" else 1)
    head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n"
    return (head + f"Content-Length: {len(payload)+1}\r\n\r\n").encode() + payload


def request(conn, prefix):
    content = b""
    while b"\r\n\r\n" not in content:
        part = conn.recv(4096)
        assert part and len(content) < 8192
        content += part
    head, data = content.split(b"\r\n\r\n", 1)
    first, *rows = head.decode("ascii").split("\r\n")
    method, url, version = first.split(" ")
    assert method == "POST" and version == "HTTP/1.1"
    empty, base, case, path = url.split("/", 3)
    assert empty == "" and base == prefix and path in apis
    assert case in cases or case in batch_cases or case in attempt_cases
    headers = {k.lower(): v for k, v in (row.split(": ", 1) for row in rows)}
    assert len(headers) == len(rows) and "transfer-encoding" not in headers
    key, value = (
        ("x-api-key", "lab-only")
        if path == "v1/messages"
        else ("authorization", "Bearer lab-only")
    )
    assert headers[key] == value and head.count(b"lab-only") == 1
    assert set(headers) & {"x-api-key", "authorization"} == {key}
    n = int(headers["content-length"])
    assert 0 < n < 16384
    while len(data) < n:
        part = conn.recv(n - len(data))
        assert part
        data += part
    assert len(data) == n
    b = json.loads(data)
    assert b["model"] == "writer" and type(b["stream"]) is bool
    (tool,) = b["tools"]
    schema = dict(
        type="object", properties=dict(file=dict(type="string")), required=["file"]
    )
    read = dict(name="read", description="查看文件")
    if path == "chat/completions":
        assert tool == dict(type="function", function=dict(read, parameters=schema))
    elif path == "responses":
        assert tool == dict(type="function", **read, parameters=schema)
    else:
        assert tool == dict(read, input_schema=schema)
    if case == "batch":
        case = check_history(path, b)
    return path, case, b["stream"]


def expired(*_):
    raise TimeoutError("回环验证超时")


def serve(server, tls, prefix, child):
    seen = []
    while child.poll() is None:
        if not select.select([server], [], [], 0.05)[0]:
            continue
        assert len(seen) < 30, "请求次数过多"
        raw, _ = server.accept()
        with raw:
            raw.settimeout(4)
            with tls.wrap_socket(raw, server_side=True) as conn:
                item = request(conn, prefix)
                seen.append(item)
                path, case, stream = item
                reply = "text" if case in {"paired", "repaired"} else case
                if case in attempt_cases:
                    conn.sendall(attempt_response(prefix, path, case, seen.count(item)))
                else:
                    conn.sendall(response(prefix, path, reply, stream))
                if case in paused or case == "stopped":
                    # Leave HTTP and SSE open. SDK idle timeout is four seconds.
                    conn.settimeout(2)
                    try:
                        assert conn.recv(1) == b"", "unexpected client data"
                    except ConnectionResetError:
                        pass
                    print(prefix, path, case, "客户端已先断开，未发送尾帧")
    assert not select.select([server], [], [], 0)[0]
    return seen


def trial(cmd, prefix):
    with tempfile.TemporaryDirectory() as tmp, socket.socket() as server:
        cert = Path(tmp) / "only.pem"
        key = Path(tmp) / "key.pem"
        empty = Path(tmp) / "empty"
        empty.mkdir()
        subprocess.run(
            [
                "openssl",
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=localhost",
                "-addext",
                "subjectAltName=IP:127.0.0.1",
                "-keyout",
                key,
                "-out",
                cert,
            ],
            check=True,
            capture_output=True,
            timeout=10,
        )
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, key)
        key.unlink()
        server.bind(("127.0.0.1", 0))
        server.listen(2)
        env = dict(
            SSL_CERT_FILE=str(cert),
            SSL_CERT_DIR=str(empty),
            LAB_PREFIX=prefix,
            LAB_PORT=str(server.getsockname()[1]),
        )
        with tempfile.TemporaryFile() as log:
            with subprocess.Popen(
                cmd, env=env, stdout=log, stderr=subprocess.STDOUT
            ) as child:
                try:
                    signal.alarm(45)
                    seen = serve(server, tls, prefix, child)
                finally:
                    signal.alarm(0)
                    if child.poll() is None:
                        child.kill()
                    child.wait(timeout=4)
                    assert log.tell() < 64000
                    log.seek(0)
                    out = log.read().decode()
                    if child.returncode:
                        print(out, file=sys.stderr)
    return child.returncode, seen, out


def verify_matrix(binary, prefix):
    cmd = [binary, "--exact", "matrix", "--nocapture"]
    code, seen, out = trial(cmd, prefix)
    expected = [
        (path, case, stream)
        for path in apis
        for case in cases
        for stream in [False, True]
        if stream or case not in cuts
    ]
    assert code == 0 and seen == expected, (code, seen)
    assert "1 passed; 0 failed; 0 ignored;" in out and out.count("checked ") == len(expected) == 30
    assert [s for s in out.splitlines() if s.startswith("case ")] == [
        f"case {apis[path]} {case} {str(stream).lower()}"
        for path, case, stream in seen
    ]
    print(prefix, "契约", len(seen), "次回环请求核对通过")


def verify_example(binary, prefix):
    discard = "丢弃候选，检查协议或参数"
    review = "整批待审批，尚未执行"
    actions = {
        "text": (0, 0, "核验正文"),
        "wrong": (2, 0, discard),
        "length": (2, 0, "丢弃候选，调整预算"),
        "eof": (2, 0, discard),
        "broken": (2, 0, "待查原请求，勿重发"),
        "tool": (2, 2, review),
        "half": (2, 0, discard),
        "misplaced": (1, 0, discard),
        "batch": (2, 2, review),
    }
    plan, lines = [], []
    for path, api in apis.items():
        for case, (count, queued, action) in actions.items():
            if case != "misplaced" or path == "responses":
                plan.append((path, case, True))
                lines.extend([f"{api} {case}", f"  预览 {count} 项，待审 {queued} 项", f"  {action}"])
    code, seen, out = trial([binary], prefix)
    assert code == 0 and seen == plan, (code, seen)
    assert out.splitlines() == lines
    print(out, end="")
    print(prefix, "示例", len(seen), "次回环请求核对通过")


def verify_batches(binary, prefix):
    plan = []
    for path in apis:
        if path == "responses":
            plan.extend([(path, "misplaced", True), (path, "hold", True)])
        plan.extend((path, c, True) for c in ["half", "cut", "damaged", "cancel", "batch"])
        plan.extend((path, c, False) for c in ["batch", "paired", "repaired"])
    cmd = [binary, "--exact", "batches", "--nocapture"]
    code, seen, out = trial(cmd, prefix)
    assert code == 0 and seen == plan, (code, seen)
    assert "1 passed; 0 failed;" in out
    print(out, end="")
    print(prefix, "交错与回填", len(seen), "次回环请求核对通过")


def verify_charges(binary):
    code, seen, out = trial([binary, "--exact", "charges"], "one")
    expected = [(path, case, True) for path in apis for case in ("tool", "broken")]
    assert code == 0 and "1 passed; 0 failed;" in out, (code, out)
    assert seen == expected, seen
    print("三协议估价与跟踪核对通过，六次实际收件。")


def verify_attempts(binary):
    code, seen, out = trial([binary, "--exact", "reconcile_attempts"], "one")
    expected = ["once", "withdraw", "recover", "recover", "interrupted", "stopped"]
    assert code == 0 and "1 passed; 0 failed;" in out, (code, out)
    assert seen == [("chat/completions", case, True) for case in expected], seen
    print("记录与授权核对通过，七次调用，六次实际收件。")


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, expired)
    products = build()
    verify_attempts(products["attempts"])
    verify_charges(products["matrix"])
    for prefix in ("one", "two"):
        verify_matrix(products["matrix"], prefix)
        verify_batches(products["matrix"], prefix)
        verify_example(products["read"], prefix)

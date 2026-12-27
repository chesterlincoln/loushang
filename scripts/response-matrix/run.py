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
from wire import apis, cases, cuts, response  # noqa: E402


def build():
    command = [
        "cargo",
        "build",
        "--frozen",
        "--message-format=json-render-diagnostics",
        "--test",
        "matrix",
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
    assert set(binaries) == {"matrix", "read"}
    return binaries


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
    assert empty == "" and base == prefix and case in cases and path in apis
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
                conn.sendall(response(prefix, *item))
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


def verify(binary, prefix, test):
    cmd = [binary, "--exact", "matrix", "--nocapture"] if test else [binary]
    code, seen, out = trial(cmd, prefix)
    expected = [
        (path, case, stream)
        for path in apis
        for case in cases
        for stream in [False, True]
        if stream or (test and case not in cuts)
    ]
    assert code == 0 and seen == expected, (code, seen)
    if test:
        assert (
            "1 passed; 0 failed; 0 ignored;" in out
            and out.count("checked ") == len(expected) == 30
        )
        assert [s for s in out.splitlines() if s.startswith("case ")] == [
            f"case {apis[path]} {case} {str(stream).lower()}"
            for path, case, stream in seen
        ]
    else:
        actions = [
            "核验正文",
            "丢弃候选，检查协议或参数",
            "丢弃候选，调整预算",
            "丢弃候选，检查协议或参数",
            "待查原请求，勿重发",
            "整批待审批，尚未执行",
        ]
        assert out.splitlines() == [
            f"{api} {case} {action}"
            for api in apis.values()
            for case, action in zip(cases, actions, strict=True)
        ]
        print(out, end="")
    print(prefix, "契约" if test else "示例", len(seen), "次回环请求核对通过")


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, expired)
    products = build()
    for prefix in ("one", "two"):
        verify(products["matrix"], prefix, True)
        verify(products["read"], prefix, False)

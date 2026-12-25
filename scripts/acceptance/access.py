"""Probe the published local contract on an isolated offline sample."""

import argparse
import http.client
import json
import signal
import subprocess
import tempfile
from pathlib import Path
from urllib.parse import urlsplit

parser = argparse.ArgumentParser()
parser.add_argument("--binary", default="target/debug/loushang")
binary = str(Path(parser.parse_args().binary).resolve())
with tempfile.TemporaryDirectory() as d:
    root = Path(d) / "project"
    subprocess.run([binary, "sample", "--root", root], check=True)
    p = subprocess.Popen(
        [binary, "web", "--root", root, "--exercise", "--state", Path(d) / "state"],
        stdout=subprocess.PIPE,
        text=True,
    )
    try:
        link = urlsplit(p.stdout.readline().strip())
        assert link.hostname == "127.0.0.1" and link.fragment
        origin = "http://" + link.netloc

        def request(path, body=None, token="", **override):
            c = http.client.HTTPConnection(link.hostname, link.port, timeout=5)
            headers = {"Content-Type": "application/json", "Origin": origin}
            if token:
                headers.update(Authorization="Bearer " + token)
            headers.update(override)
            try:
                c.request(
                    "GET" if body is None else "POST",
                    path,
                    None if body is None else json.dumps(body),
                    headers,
                )
                r = c.getresponse()
                assert r.getheader("Access-Control-Allow-Origin") is None
                assert "frame-ancestors 'none'" in r.getheader(
                    "Content-Security-Policy", ""
                )
                assert r.getheader("Cache-Control") == "no-store"
                return r.status, r.read()
            finally:
                c.close()

        def denied(*a, **kw):
            code, body = request(*a, **kw)
            assert 400 <= code < 500 and body == b"{}"

        bind = "/v1/bind"
        rpc = "/v1/rpc"
        ticket = {"code": link.fragment}
        view = {"op": "view", "after": 0}
        assert request("/")[0] == 200
        denied("/private")
        denied(bind, ticket, Origin="https://example.org")
        denied(bind, ticket, Host="localhost")
        denied(bind, ticket, **{"Content-Type": "text/plain"})
        denied(bind, {"code": "bad"})
        denied(bind, ticket, "unused")
        denied(bind, ticket, origin=origin)
        denied(rpc, view)
        code, body = request(bind, ticket)
        assert code == 200
        token = json.loads(body)["token"]
        denied(bind, ticket)
        denied(rpc, view, "wrong")
        denied(rpc, view, link.fragment)
        denied(bind, {"code": token})
        denied(rpc, view, token, authorization="Bearer " + token)
        denied(rpc, view, token, Origin="null")
        denied(rpc, {**view, "writer": True}, token)
        denied(rpc, {"op": "send", "id": "input", "text": "x" * 150000}, token)
        denied(rpc, {"op": "approve", "id": 99, "allow": True}, token)
        code, body = request(rpc, view, token)
        assert code == 200 and json.loads(body)["phase"] == "idle"
        assert token.encode() not in body and link.fragment.encode() not in body
        print("PASS access, replay, content limits, stale approval and inert view")
    finally:
        p.send_signal(signal.SIGINT)
        p.wait(timeout=6)

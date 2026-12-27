"""Linux 交互式契约。只在临时目录启动传入的候选程序。"""
import contextlib
import errno
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import tempfile
import termios
import time

if not __debug__:
    sys.exit("必须启用断言")

program = Path(sys.argv[1]).resolve(strict=True)
args = [program, "browse", "--tree", "src", "--ext", "rs"]
confirm = "其他输入退出。"
ready = "q 退出"


def receive(fd, marker):
    end = time.monotonic() + 5
    data = bytearray()
    while not marker or marker.encode() not in data:
        if not select.select([fd], [], [], max(0, end - time.monotonic()))[0]:
            raise TimeoutError((marker, data))
        try:
            chunk = os.read(fd, 8192)
        except OSError as e:
            if e.errno != errno.EIO:
                raise
            break
        if not chunk:
            break
        data.extend(chunk)
        assert len(data) < 65536
    value = data.decode().replace("\r\n", "\n")
    print(value, end="")
    assert "\x1b" not in value and "PRIVATE_RECORD" not in value
    assert marker in value, (marker, value)
    return value


@contextlib.contextmanager
def terminal(repo, roots, *, code=0, width=80, redirect=None):
    env = dict(os.environ, NO_COLOR="1", TERM="dumb")
    if roots is None:
        env.pop("LOUSHANG_PRIVATE_ROOTS", None)
    else:
        env["LOUSHANG_PRIVATE_ROOTS"] = os.pathsep.join(map(str, roots))
    master, slave = pty.openpty()
    try:
        termios.tcsetwinsize(slave, (24, width))
        print(f"--- {width}×24")
        child = subprocess.Popen(
            args, cwd=repo, env=env, stderr=slave,
            stdin=subprocess.DEVNULL if redirect == "input" else slave,
            stdout=subprocess.DEVNULL if redirect == "output" else slave,
        )
    finally:
        os.close(slave)

    def type_line(text, marker=ready):
        if text is not None:
            payload = b"\x04" if text == "EOF" else (text + "\n").encode()
            assert os.write(master, payload) == len(payload)
        return receive(master, marker)

    try:
        yield type_line, lambda: receive(master, confirm)
        receive(master, "")
        assert child.wait(5) == code
    finally:
        os.close(master)
        if child.poll() is None:
            child.kill()
            child.wait()


def browse(repo, roots):
    with terminal(repo, roots, width=40) as (send, start):
        assert "sum.rs" not in start()
        first = send("y")
        assert "[1] src/sum.rs" in first and "省略" in first and "fn total" not in first
        assert "injected" not in first and "ctl" not in first
        assert "本页编号" in send("0")
        assert "256 字节" in send("/")
        assert "未找到" in send("/nothing")
        assert "首次命中第 2 行" in send("/total")
        preview = send("1")
        assert '2 │ "fn total() -> i64 { 0 }"' in preview
        assert "截断" in preview and "仍有后续" in preview
        assert "src/sum.rs" in send("l")
        assert "sum.rs" not in send("r", confirm)
        assert "src/sum.rs" in send("y")
        assert "已关闭" in send("q", "")


def failures(repo, roots):
    with terminal(repo, roots) as (send, start):
        start()
        assert "sum.rs" not in send("n", "")
    for config in ([], None):
        with terminal(repo, config, code=2) as (send, _):
            assert "LOUSHANG_PRIVATE_ROOTS" in send(None, "")
    secret = repo / "private"
    secret.mkdir(mode=0o700)
    history = secret / "old.rs"
    history.write_text("PRIVATE_RECORD")
    with terminal(repo, [*roots, secret], code=2) as (send, _):
        refused = send(None, "")
        assert "私有区" in refused and confirm not in refused
    assert history.read_text() == "PRIVATE_RECORD"
    secret.rename(repo.parent / "former")
    with terminal(repo, roots, code=2) as (send, start):
        start()
        send("y")
        send("/total")
        (repo / "src/sum.rs").write_text("obsolete")
        conflict = send("1", "")
        assert "已变化" in conflict and "obsolete" not in conflict
    with terminal(repo, roots, code=2) as (send, start):
        start()
        send("y")
        repo.rename(repo.parent / "prior")
        repo.mkdir()
        assert "已变化" in send("r", "")


def pages(repo, roots):
    for n in range(8):
        (repo / f"src/t{n}.rs").touch()
    with terminal(repo, roots) as (send, start):
        start()
        assert "第 1/2 页" in send("y")
        assert "本页编号" in send("9")
        assert "[9] src/t7.rs" in send("n")
        assert "空文件" in send("9")
        assert "第 1/2 页" in send("p")
        send("q", "")


def arguments(repo):
    help_text = subprocess.check_output([program, "--help"], cwd=repo, timeout=5)
    assert b"browse" in help_text and b"LOUSHANG_PRIVATE_ROOTS" in help_text
    for extra in (["--exercise"], ["--model", "test"], ["--read", "sum.rs"],
                  ["--edit", "sum.rs"], ["--plugin", "abc"], ["--session", "test"],
                  ["--state", "private"], ["--history"], ["--check", "/usr/bin/true"]):
        bad = subprocess.run([*args, *extra], cwd=repo, capture_output=True, timeout=5)
        assert bad.returncode == 2 and b"--tree" in bad.stderr and not bad.stdout
    for argv in ([program, "browse"], [program, "cli", "--ext", "rs"]):
        bad = subprocess.run(argv, cwd=repo, capture_output=True, timeout=5)
        assert bad.returncode == 2 and b"--ext" in bad.stderr


def unusable_terminals(repo, state):
    left, keyboard = pty.openpty()
    right, output = pty.openpty()
    try:
        env = dict(os.environ, LOUSHANG_PRIVATE_ROOTS=str(state))
        os.write(left, b"y\n1\nq\n")
        done = subprocess.run(args, cwd=repo, env=env, stdin=keyboard, stdout=output,
                              stderr=subprocess.PIPE, timeout=5)
        assert done.returncode == 2 and "同一终端" in done.stderr.decode()
        assert not select.select([right], [], [], 0)[0]
        # 两个复用主端的 stat 可以相同，不能据此认定接收者一致。
        done = subprocess.run(args, cwd=repo, env=env, stdin=left, stdout=right,
                              stderr=subprocess.PIPE, timeout=5)
        assert done.returncode == 2 and "同一终端" in done.stderr.decode()
        assert not select.select([output], [], [], 0)[0]
        with open(os.ttyname(keyboard), "wb") as writer:
            done = subprocess.run(args, cwd=repo, env=env, stdin=writer, stdout=keyboard,
                                  stderr=subprocess.PIPE, timeout=5)
            assert done.returncode == 2 and "输入失败" in done.stderr.decode()
        with open(os.ttyname(keyboard), "rb") as reader:
            done = subprocess.run(args, cwd=repo, env=env, stdin=keyboard, stdout=reader,
                                  stderr=subprocess.PIPE, timeout=5)
            assert done.returncode == 2 and "显示失败" in done.stderr.decode()
    finally:
        for fd in (left, keyboard, right, output):
            os.close(fd)


def limits(repo, roots):
    for stream in ["input", "output"]:
        with terminal(repo, roots, code=2, redirect=stream) as (send, _):
            assert "不支持重定向" in send(None, "")
    with terminal(repo, roots) as (send, start):
        start()
        send("y")
        assert "已关闭" in send("EOF", "")
    with terminal(repo, roots, code=2) as (send, start):
        start()
        send("y")
        assert "过长" in send("x" * 270, "")
    folder = repo / "src"
    for _ in range(33):
        folder /= "a"
    folder.mkdir(parents=True)
    with terminal(repo, roots, code=2) as (send, start):
        start()
        assert "超出限额" in send("y", "")
    folder.rmdir()


with tempfile.TemporaryDirectory() as d:
    base = Path(d).resolve()
    state = base / "state"
    state.mkdir(mode=0o700)
    repo = base / "shop"
    src = repo / "src"
    src.mkdir(parents=True)
    (src / "sum.rs").write_text("// 销售\nfn total() -> i64 { 0 }\n\x1b[31m" + "x" * 180 + "\n" * 7)
    (src / "skip.txt").write_text("PRIVATE_RECORD")
    (src / "odd\n[5] injected.rs").write_text("PRIVATE_RECORD")
    (src / "ctl\x1b[31m.rs").write_text("PRIVATE_RECORD")
    redirected = subprocess.run(args, cwd=repo, stdin=subprocess.DEVNULL,
                                capture_output=True, timeout=5)
    assert redirected.returncode == 2 and not redirected.stdout
    assert "不支持重定向" in redirected.stderr.decode()
    arguments(repo)
    unusable_terminals(repo, state)
    limits(repo, [state])
    browse(repo, [state])
    pages(repo, [state])
    failures(repo, [state])

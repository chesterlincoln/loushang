"""Drive a private tmux server through the public TUI. Requires tmux, UTF-8 and bwrap."""

from pathlib import Path
import subprocess
import argparse
import tempfile
import re
import time
import shlex

parser = argparse.ArgumentParser()
parser.add_argument("--binary", default="target/debug/loushang")
binary = str(Path(parser.parse_args().binary).resolve())
home = Path(tempfile.mkdtemp(prefix="loushang-tui-"))
print("Evidence", home, flush=True)
root = home / "project"
subprocess.run([binary, "sample", "--root", root], check=True)
src = root / "addition.py"
original = src.read_text()
test = root / "test_addition.py"
expected = test.read_bytes()


def tm(*args, check=True):
    return subprocess.run(
        ["tmux", "-S", str(home / "mux"), "-f", "/dev/null", *args],
        text=True,
        capture_output=True,
        check=check,
    )


def capture():
    return tm("capture-pane", "-p").stdout


def wait(what, timeout=8):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        screen = capture()
        match = re.search(what, screen)
        if match:
            with (home / "screen.txt").open("a") as log:
                print(screen, file=log)
            return match
        time.sleep(0.03)
    raise AssertionError((what, screen))


def key(*args):
    tm("send-keys", *args)


def say(s):
    key("-l", "--", s)
    key("Enter")


def start():
    cmd = shlex.join(
        [
            binary,
            "tui",
            "--exercise",
            "--root",
            str(root),
            "--state",
            str(home / "state"),
        ]
    )
    tm("new-session", "-d", "-x", "108", "-y", "32", cmd)
    wait("输入任务")


def pending(op, old="0"):
    n = wait(r"核对提案 #(?!" + old + r" )([0-9]+) ").group(1)
    assert op in capture()
    return n


def close():
    key("C-c")
    for _ in range(80):
        if tm("has-session", check=False).returncode:
            return
        time.sleep(0.05)
    raise AssertionError("exit timed out")


try:
    start()
    wait("本地练习")
    say("慢响应")
    wait("处理中")
    key("Escape")
    wait("已停止")
    say("断开")
    expired = pending("只读验证")
    tm("kill-server")
    time.sleep(0.3)
    start()
    wait("上次运行中断")
    assert src.read_text() == original
    say("修复加法，拒绝后再申请一次")
    n = pending("只读验证")
    tm("resize-window", "-x", "46", "-y", "14")
    wait("核对提案 #" + n)
    tm("set-buffer", "--", ":yes " + n + "\n")
    tm("paste-buffer", "-p")
    time.sleep(0.25)
    wait(r"> :yes " + n)
    assert "核对提案 #" + n in capture()
    for _ in range(len(n) + 6):
        key("BSpace")
    say(":yes 999")
    wait("操作未受理")
    for _ in range(8):
        key("BSpace")
    tm("resize-window", "-x", "108", "-y", "32")
    say(":yes " + n)
    w = pending("只替换", n)
    wait("AssertionError")
    say(":no " + w)
    w2 = pending("已拒绝", w)
    assert src.read_text() == original
    say(":yes " + w2)
    last = pending("已写入", w2)
    say(":yes " + last)
    wait("原有两个断言")
    wait("修复已验证")
    assert (
        src.read_text() == original.replace("a - b", "a + b")
        and expected == test.read_bytes()
    )
    key("PageUp")
    wait("只替换")
    key("PageDown")
    wait("2 checks passed")
    close()
    start()
    wait("修复已验证")
    close()
    print("PASS tui")
finally:
    tm("kill-server", check=False)

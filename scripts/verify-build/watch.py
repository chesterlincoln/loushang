"""单次 Linux 验证，串行监管可信、不会脱离进程组的构建工具。"""
import ctypes
import os
import selectors
import signal
import subprocess
import time


class Failure(Exception):
    """只传递固定错误类别给公开回执。"""


LIMITS = dict(seconds=120, output=2 << 20, disk=512 << 20)
cancelled = False


def cancel(_signum, _frame):
    global cancelled
    cancelled = True


def supervise():
    # Linux PR_SET_CHILD_SUBREAPER。Cargo 被终止后接管并回收它的子任务。
    if ctypes.CDLL(None).prctl(36, 1, 0, 0, 0) != 0:
        raise Failure("subreaper")
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, cancel)


def check(deadline):
    if cancelled:
        raise Failure("cancelled")
    if time.monotonic() >= deadline:
        raise Failure("timeout")


def disk(root):
    total = 0
    for base, _, names in root.walk(on_error=raise_io):
        for name in names:
            try:
                total += (base / name).lstat().st_size
            except FileNotFoundError:
                continue  # Cargo 可能刚刚重命名临时文件。
    if total > LIMITS["disk"]:
        raise Failure("disk")


def raise_io(error):
    if not isinstance(error, FileNotFoundError):
        raise error


def reap(proc):
    # 在回收组长前终止整个进程组，避免组号已被重用。
    os.killpg(proc.pid, signal.SIGKILL)
    proc.wait(timeout=5)
    until = time.monotonic() + 5
    while time.monotonic() < until:
        try:
            if os.waitpid(-proc.pid, os.WNOHANG)[0] == 0:
                time.sleep(.01)
        except ChildProcessError:
            return
    raise Failure("reap")


def monitor(proc, root, deadline):
    output = bytearray()
    remaining = LIMITS["output"]
    next_scan = 0
    flags = os.WEXITED | os.WNOHANG | os.WNOWAIT
    with selectors.DefaultSelector() as pipes:
        for stream in (proc.stdout, proc.stderr):
            pipes.register(stream, selectors.EVENT_READ)
        while pipes.get_map() or not os.waitid(os.P_PID, proc.pid, flags):
            check(deadline)
            if time.monotonic() >= next_scan:
                disk(root)
                next_scan = time.monotonic() + .25
            for key, _ in pipes.select(.025):
                chunk = os.read(key.fd, 65536)
                if not chunk:
                    pipes.unregister(key.fd)
                remaining -= len(chunk)
                if remaining < 0:
                    raise Failure("output")
                if key.fileobj is proc.stdout:
                    output.extend(chunk)
    disk(root)
    check(deadline)
    return bytes(output)


def run(record, root, env, deadline, stage, args):
    record["step"] = stage
    check(deadline)
    cwd = root / "run" if stage == "run" else root
    proc = subprocess.Popen(args, env=env, cwd=cwd, start_new_session=True,
                            stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    with proc.stdout, proc.stderr:
        try:
            data = monitor(proc, root, deadline)
        finally:
            reap(proc)
            record[stage] = proc.returncode
        if proc.returncode and stage != "build":
            raise Failure("exit")
        return data

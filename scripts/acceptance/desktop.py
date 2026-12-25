"""Use desktop.sh to run on an isolated virtual X server."""

import argparse
import os
import subprocess
import time
import tempfile
from pathlib import Path
from PIL import ImageGrab
from check import verify

if "xvfb-run." not in os.environ.get("XAUTHORITY", ""):
    raise SystemExit("Run with desktop.sh on its private Xvfb display")

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gtk, Gdk  # noqa: E402

parser = argparse.ArgumentParser()
parser.add_argument("--binary", default="target/debug/loushang")
binary = Path(parser.parse_args().binary).resolve()
dir = Path(tempfile.mkdtemp(prefix="loushang-desktop-"))
print("Evidence", dir, flush=True)
root = dir / "project"
subprocess.run([binary, "sample", "--root", root], check=True)
source = root / "addition.py"
original = source.read_bytes()
p = None
window = None


def xd(*args):
    return subprocess.check_output(
        ["xdotool", *map(str, args)], text=True, timeout=12
    ).strip()


def key(k):
    xd("key", "--clearmodifiers", k)


def click(x, y):
    xd("mousemove", x, y, "click", 1)


def snap(name=None):
    image = ImageGrab.grab(xdisplay=os.environ["DISPLAY"], bbox=(0, 0, 1160, 800))
    if name:
        image.save(dir / (name + ".png"))
    return image


def wait(cond):
    for _ in range(100):
        if cond(snap()):
            return
        time.sleep(0.09)
    raise AssertionError("window not ready")


def solid(img, x, lo, hi):
    return sum(img.getpixel((x, y))[:3] == (8, 118, 101) for y in range(lo, hi)) > 10


def pending(name):
    xd("mousemove", 524, 415)
    wait(lambda img: solid(img, 1050, 590, 685))
    time.sleep(0.15)
    snap(name)


def start(name):
    global p, window
    p = subprocess.Popen(
        [binary, "gui", "--root", root, "--state", dir / "state", "--exercise"]
    )
    window = xd("search", "--sync", "--onlyvisible", "--name", "Loushang").splitlines()[
        0
    ]
    xd("windowfocus", window)
    geometry = xd("getwindowgeometry", "--shell", window)
    assert all(
        v in geometry.splitlines() for v in ["X=0", "Y=0", "WIDTH=1160", "HEIGHT=800"]
    )
    wait(lambda img: solid(img, 24, 12, 56))
    time.sleep(0.9)
    snap(name)


def paste(s):
    click(410, 667)
    clip = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
    clip.set_text(s, -1)
    key("ctrl+v")
    for _ in range(45):
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        time.sleep(0.012)


def finish():
    key("ctrl+q")
    assert p.wait(timeout=6) == 0


try:
    start("intro")
    paste("慢响应")
    key("ctrl+Return")
    time.sleep(0.75)
    snap("generating")
    key("Escape")
    time.sleep(0.7)
    snap("stopped")
    paste("关闭窗口后恢复")
    key("ctrl+Return")
    pending("before-disconnect")
    p.kill()
    p.wait(timeout=5)
    time.sleep(0.8)
    assert source.read_bytes() == original
    start("recovered")
    paste("修复加法，拒绝后再申请一次。" + "只修正加法。" * 45)
    key("Tab")
    snap("focus")
    click(1051, 732)
    pending("check")
    # Wait for a real layout change, not just key delivery.
    def wider(img):
        return img.getpixel((285, 100)) == img.getpixel((5, 100))

    assert not wider(snap())
    key("ctrl+equal")
    wait(wider)
    snap("zoom")
    key("ctrl+0")
    wait(lambda img: not wider(img))
    xd("windowsize", window, 465, 630)
    time.sleep(0.5)
    snap("narrow")
    xd("windowsize", window, 1160, 800)
    time.sleep(0.5)
    pending("restored")
    click(1060, 655)
    time.sleep(0.65)
    pending("diff")
    click(989, 655)
    time.sleep(0.65)
    pending("resubmit")
    assert source.read_bytes() == original
    xd("mousemove", 1060, 655, "click", "--repeat", 2, "--delay", 75, 1)
    time.sleep(0.6)
    pending("retest")
    assert source.read_bytes() != original
    click(1060, 655)
    time.sleep(1.8)
    snap("verified")
    xd("mousemove", 600, 350, "click", "--repeat", 6, 4)
    time.sleep(0.35)
    snap("scroll")
    finish()
    start("reopened")
    finish()
    verify(root)
    print("PASS desktop artifacts; inspect saved screenshots for UI states")
except BaseException:
    snap("failure")
    raise
finally:
    if p and p.poll() is None:
        p.terminate()

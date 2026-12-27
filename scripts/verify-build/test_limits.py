"""Linux 真实进程组与限额。不依赖工作区 Cargo 输出。"""
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest

import watch


class Limits(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        watch.supervise()

    def failure(self, root, expected, code, timeout=5):
        record = {}
        args = [sys.executable, "-I", "-c", code]
        with self.assertRaisesRegex(watch.Failure, "^" + expected + "$"):
            watch.run(record, root, {}, time.monotonic() + timeout, "probe", args)
        self.assertIn("probe", record)

    def test_timeout_reaps_grandchild(self):
        with tempfile.TemporaryDirectory(dir=sys.argv[1]) as temp:
            root = Path(temp)
            self.failure(root, "timeout", """
import os, time
if os.fork() == 0:
    with open("child", "w") as child:
        child.write(str(os.getpid()))
time.sleep(30)
""", timeout=1)
            pid = int((root / "child").read_text())
            with self.assertRaises(ProcessLookupError):
                os.kill(pid, 0)

    def test_output(self):
        with tempfile.TemporaryDirectory(dir=sys.argv[1]) as temp:
            self.failure(Path(temp), "output", 'print("x" * 2100000)')

    def test_disk(self):
        with tempfile.TemporaryDirectory(dir=sys.argv[1]) as temp:
            self.failure(Path(temp), "disk", 'open("sparse", "wb").truncate(513 << 20)')


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1], verbosity=2)

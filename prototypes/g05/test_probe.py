"""从外部核对两个工程的输入、实际输出、所用库与程序。"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

PROBE = Path(__file__).with_name("probe.py").resolve()


class Isolation(unittest.TestCase):
    def test_opposite(self):
        with tempfile.TemporaryDirectory(dir=sys.argv[1]) as folder:
            base = Path(folder)
            shared = base / "shared"
            env = dict(os.environ, CARGO_BUILD_BUILD_DIR=str(shared),
                       CARGO_TARGET_DIR=str(shared))
            receipts = []
            for case, value in (("candidate", "true"), ("mutation", "false")):
                run = subprocess.run([sys.executable, "-B", PROBE, base, case],
                                     env=env, capture_output=True, text=True)
                print(run.stdout, end="", flush=True)
                self.assertEqual(run.returncode, 0, run.stderr)
                receipt = json.loads(run.stdout)
                self.assertTrue(receipt["ok"])
                self.assertEqual(receipt["case"], case)
                self.assertEqual(receipt["fresh"], {"policy": False, "client": False})
                self.assertEqual(receipt["value"], value)
                self.assertEqual((receipt["build"], receipt["run"]), (0, 0))
                root = base / receipt["attempt"]
                self.assertEqual(root.resolve().parent, base)
                for name, digest in receipt["files"].items():
                    path = (root / name).resolve(strict=True)
                    self.assertTrue(path.is_relative_to(root))
                    self.assertEqual(hashlib.sha256(path.read_bytes()).hexdigest(), digest)
                receipts.append(receipt)
            self.assertFalse(shared.exists())
            first, second = receipts
            self.assertNotEqual(first["attempt"], second["attempt"])
            self.assertNotEqual(first["files"]["policy/lib.rs"], second["files"]["policy/lib.rs"])
            for key in ("library", "program"):
                self.assertNotEqual(first["files"][first[key]], second["files"][second[key]])
            self.assertEqual(first["files"]["main.rs"], second["files"]["main.rs"])


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1])

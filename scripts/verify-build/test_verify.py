"""运行 python3 -B scripts/verify-build/test_verify.py /绝对临时目录。"""
import hashlib
import json
import shutil
import tempfile
from pathlib import Path
import signal
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
BASE = Path(sys.argv[1])
ENTRY = HERE / "verify-build"
sys.path.insert(0, str(HERE.parents[1] / "prototypes/g05"))
import test_probe  # noqa: E402

# 相同输入、消费者与断言，只换入口。
test_probe.PROBE = ENTRY
Isolation = test_probe.Isolation


def invoke(base, case, entry=ENTRY):
    result = subprocess.run([sys.executable, "-B", entry, base, case],
                            text=True, capture_output=True, timeout=180)
    print(result.stderr, result.stdout, sep="", end="", flush=True)
    return result, json.loads(result.stdout)


def changed_client(source, code):
    # 只在独立副本冻结故障版，不开放外部脚本参数。
    repo = Path(tempfile.mkdtemp(dir=BASE))
    copy = repo / "scripts/verify-build"
    shutil.copytree(HERE, copy)
    manifest = copy / "inputs.sha256"
    lines = []
    for line in manifest.read_text().splitlines():
        sha, name = line.split()
        dest = repo / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if name == source:
            dest.write_text(code)
            sha = hashlib.sha256(dest.read_bytes()).hexdigest()
        else:
            shutil.copyfile(HERE.parents[1] / name, dest)
        lines.append(f"{sha}  {name}\n")
    manifest.write_text("".join(lines))
    return copy / "verify-build"


class Verify(unittest.TestCase):
    def test_reject(self):
        result, record = invoke(BASE / "missing", "candidate")
        self.assertEqual(result.returncode, 2)
        self.assertEqual(record["error"], "base")
        self.assertNotIn(str(BASE), result.stderr + result.stdout)

    def test_workspace(self):
        with tempfile.TemporaryDirectory(dir=BASE) as temp:
            base = Path(temp)
            manifest = base / "Cargo.toml"
            manifest.write_text('[workspace]\nmembers=["g05-*"]\nresolver="3"\n')
            result, record = invoke(base, "candidate")
            self.assertEqual((result.returncode, record["error"]), (2, "workspace"))
            self.assertEqual(list(base.iterdir()), [manifest])

    def test_config(self):
        with tempfile.TemporaryDirectory(dir=BASE) as temp:
            base = Path(temp)
            (base / ".cargo").mkdir()
            (base / ".cargo/config.toml").write_text('[build]\ntarget-dir="/wrong"\n')
            result, record = invoke(base, "candidate")
            self.assertEqual((result.returncode, record["error"]), (2, "config"))
            self.assertFalse((base / record["attempt"]).exists())

    def test_wrong_value(self):
        entry = changed_client("prototypes/g05/main.rs", 'fn main() { println!("{}", !policy::allowed()); }')
        result, record = invoke(BASE, "candidate", entry)
        self.assertEqual((result.returncode, record["build"], record["run"]), (1, 0, 0))
        self.assertEqual((record["error"], record["value"]), ("value", "false"))

    def test_upper_layer(self):
        wrong = "use loushang::agent;\n" + (HERE / "catalog.rs").read_text()
        entry = changed_client("scripts/verify-build/catalog.rs", wrong)
        result, record = invoke(BASE, "catalog", entry)
        self.assertEqual((result.returncode, record["build"], record["run"]), (1, 101, None))
        self.assertEqual(record["compiler"], {"code": "E0432", "file": "main.rs", "line": 1})

    def test_cancel_retry(self):
        with subprocess.Popen([sys.executable, "-B", ENTRY, BASE, "catalog"], stdout=subprocess.PIPE,
                              stderr=subprocess.PIPE, text=True) as proc:
            attempt = proc.stderr.readline().strip()
            self.assertTrue(attempt.startswith("g05-"))
            root = BASE / attempt
            self.assertTrue((root / "start.json").is_file())
            proc.send_signal(signal.SIGTERM)
            out, err = proc.communicate(timeout=15)
            print(out, end="", flush=True)
            self.assertEqual(proc.returncode, 1, err)
            self.assertEqual(json.loads(out)["error"], "cancelled")
        result, retry = invoke(BASE, "catalog")
        self.assertEqual(result.returncode, 0)
        self.assertNotEqual(retry["attempt"], attempt)
        self.assertEqual(retry["value"], "kimi-code:kimi-code-anthropic:kimi-for-coding")
        self.assertEqual((root / "result.json").read_text(), out)
        self.assertEqual((BASE / retry["attempt"] / "result.json").read_text(), result.stdout)


if __name__ == "__main__":
    unittest.main(argv=sys.argv[:1], verbosity=2)

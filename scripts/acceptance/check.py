"""Independently check exact exercise content in a fresh copy without executing arbitrary output."""

import sys
import subprocess
import tempfile
from pathlib import Path

broken = b"def add(a, b):\n    return a - b\n"
fixed = broken.replace(b"a - b", b"a + b")
test = b"from addition import add\nassert add(2, 3) == 5, 'expected 5'\nassert add(-4, 2) == -2\nprint('2 checks passed')\n"


def verify(root):
    if (root / "addition.py").read_bytes() != fixed or (
        root / "test_addition.py"
    ).read_bytes() != test:
        raise ValueError("unexpected output")
    with tempfile.TemporaryDirectory() as d:
        copy = Path(d)
        (copy / "test_addition.py").write_bytes(test)
        for program, code, message in [
            (broken, 1, "AssertionError: expected 5"),
            (fixed, 0, "2 checks passed"),
        ]:
            (copy / "addition.py").write_bytes(program)
            run = subprocess.run(
                ["/usr/bin/python3", "-B", "test_addition.py"],
                cwd=d,
                env={},
                capture_output=True,
                text=True,
            )
            if run.returncode != code or message not in run.stdout + run.stderr:
                raise ValueError("unexpected result")
            print(message)


if __name__ == "__main__":
    for path in sys.argv[1:]:
        verify(Path(path))

"""Independently check exact exercise content in a fresh copy without executing arbitrary output."""

import sys
import json
import re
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


def verify_reproposal(snapshot, refused, accepted):
    """Read only after exit. v1 records call ID and operation digests separately."""
    (raw,) = snapshot.values()
    log = json.loads(raw)
    if log["format"] != 1:
        raise ValueError("unknown journal format")
    entries = log["entries"]
    writes = [
        (str(row["sequence"]), row["action"]["Propose"])
        for row in entries
        if "Propose" in row["action"]
        and row["action"]["Propose"]["summary"].startswith("repair.v1 · write\n")
    ]
    (first, a), (second, b) = writes
    if (first, second) != (refused, accepted) or first == second:
        raise ValueError("unexpected write proposals")
    for proposal in [a, b]:
        if not re.fullmatch(r"[a-f0-9]{64}\.[a-f0-9]{64}", proposal["call"]):
            raise ValueError("invalid call identity")
    old_id, old_op = a["call"].split(".")
    new_id, new_op = b["call"].split(".")
    if old_id == new_id or old_op != new_op or a["summary"] != b["summary"]:
        raise ValueError("expected a new call for the same edit")
    decisions = []
    results = []
    for row in entries:
        action = row["action"]
        if "Decide" in action:
            choice = action["Decide"]
            if str(choice["proposal"]) in (first, second):
                decisions.append((str(choice["proposal"]), choice["approve"]))
        if "Result" in action and action["Result"]["call"] in (a["call"], b["call"]):
            results.append((action["Result"]["call"], action["Result"]["failed"]))
    if decisions != [(first, False), (second, True)] or results != [(b["call"], False)]:
        raise ValueError("write decision or result mismatch")
    print(
        f"PASS write #{first} declined, #{second} distinct call, same edit, executed once"
    )


if __name__ == "__main__":
    for path in sys.argv[1:]:
        verify(Path(path))

"""G05 受控原型。只接受固定的离线夹具，不接受外部工程或命令。"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def prepare(root, case):
    (root / "policy").mkdir()
    (root / "run").mkdir()
    (root / "policy/Cargo.toml").write_text(
        '[package]\nname="policy"\nversion="0.1.0"\n[lib]\npath="lib.rs"\n')
    value = {"candidate": "true", "mutation": "false"}[case]
    source = root / "policy/lib.rs"
    source.write_text("pub fn allowed()->bool{" + value + "}")
    os.utime(source, (1, 1))
    (root / "Cargo.toml").write_text(
        '[package]\nname="client"\nversion="0.1.0"\nedition="2021"\n'
        '[[bin]]\nname="client"\npath="main.rs"\n[dependencies]\npolicy={path="policy"}\n')
    (root / "main.rs").write_bytes(Path(__file__).with_name("main.rs").read_bytes())


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def artifact(items, root, name, kind, source):
    item, = [row for row in items if row["target"]["name"] == name]
    src = root / source
    if (item["fresh"] or item["target"]["kind"] != [kind] or item["features"]
            or item["target"]["src_path"] != str(src)
            or item["manifest_path"] != str(src.with_name("Cargo.toml"))):
        raise ValueError("identity")
    paths = [Path(p).resolve(strict=True) for p in item["filenames"]]
    if any(not p.is_relative_to(root / "target") for p in paths):
        raise ValueError("outside")
    if kind == "lib":
        path, = [p for p in paths if p.suffix == ".rlib"]
    else:
        path, = paths
        if str(path) != item["executable"]:
            raise ValueError("program")
    return str(path.relative_to(root))


def environment(root):
    cargo = subprocess.check_output(["rustup", "which", "cargo"], text=True, timeout=5)
    target = str(root / "target")
    return dict(PATH=f"{Path(cargo.strip()).parent}:/usr/bin:/bin", HOME=str(root),
                TMPDIR=str(root), CARGO_HOME=str(root / "cargo"),
                CARGO_BUILD_BUILD_DIR=target, CARGO_TARGET_DIR=target)


def compile_client(root, env, record):
    build = subprocess.run(["cargo", "build", "--offline", "--message-format=json"],
                           cwd=root, env=env, capture_output=True, timeout=30)
    record["build"] = build.returncode
    build.check_returncode()
    rows = [json.loads(line) for line in build.stdout.splitlines()]
    items = [row for row in rows if row["reason"] == "compiler-artifact"]
    if len(items) != 2:
        raise ValueError("unexpected targets")
    record["fresh"] = {item["target"]["name"]: item["fresh"] for item in items}
    record["library"] = artifact(items, root, "policy", "lib", "policy/lib.rs")
    record["program"] = artifact(items, root, "client", "bin", "main.rs")


def observe(root, case, record):
    prepare(root, case)
    files = record["files"]
    for name in ("Cargo.toml", "main.rs", "policy/Cargo.toml", "policy/lib.rs"):
        files[name] = digest(root / name)
    env = environment(root)
    compile_client(root, env, record)
    for name in ("Cargo.lock", record["library"], record["program"]):
        files[name] = digest(root / name)
    run = subprocess.run([root / record["program"]], cwd=root / "run",
                         env=env, capture_output=True, timeout=5)
    record["run"] = run.returncode
    run.check_returncode()
    if any(digest(root / name) != sha for name, sha in files.items()):
        raise ValueError("changed")
    record["value"] = {b"true\n": "true", b"false\n": "false"}[run.stdout]
    return record["value"] == ("true" if case == "candidate" else "false")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("base", type=Path)
    parser.add_argument("case", choices=("candidate", "mutation"))
    args = parser.parse_args()
    base = args.base
    if sys.flags.optimize or not base.is_absolute() or base.resolve() != base:
        parser.error("请使用普通 Python 和可信的绝对物理目录")
    if any((p / ".cargo" / name).exists()
           for p in (base, *base.parents) for name in ("config", "config.toml")):
        parser.error("检测到祖先 Cargo 配置")
    root = Path(tempfile.mkdtemp(dir=base, prefix="g05-"))
    record = dict(attempt=root.name, case=args.case, files={}, build=None, run=None)
    try:
        record["ok"] = observe(root, args.case, record)
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        record.update(ok=False, error=type(exc).__name__)
    print(json.dumps(record, sort_keys=True))
    return 0 if record["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())

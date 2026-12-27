"""仅生成三种已知消费工程。仓库依赖以 Cargo.lock 为准。"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import tomllib

from watch import Failure, check


HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
INDEX = "index.crates.io-1949cf8c6b5b557f"
EXPECTED = {"candidate": "true", "mutation": "false",
            "catalog": "kimi-code:kimi-code-anthropic:kimi-for-coding"}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def frozen(root, case):
    for line in (HERE / "inputs.sha256").read_text().splitlines():
        sha, name = line.split()
        synthetic = name.startswith("prototypes/")
        if synthetic != (case in ("candidate", "mutation")):
            continue
        if Path(name).is_absolute() or ".." in Path(name).parts:
            raise Failure("input")
        src = REPO / name
        if src.resolve() != src or digest(src) != sha:
            raise Failure("input")
        if synthetic or name.startswith("scripts/"):
            dest = root / "main.rs"
        elif name == "Cargo.lock":
            dest = root / name
        else:
            dest = root / "sdk" / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(src, dest)
        if digest(dest) != sha:
            raise Failure("input")


def packages(lock):
    return tomllib.loads(lock.read_text())["package"]


def dependencies(locked):
    # 主仓 lock 包括未启用的可选依赖。只取目录所需三个根的传递闭包。
    todo = {"serde", "serde_json", "url"}
    seen = set()
    while todo:
        name = todo.pop()
        seen.add(name)
        for package in locked:
            if package["name"] == name:
                todo.update({d.split()[0] for d in package.get("dependencies", [])} - seen)
                yield package


def registry(root, deadline):
    # 复制独立 sparse 索引项和校验过的发行包，不共享解包目录、配置或锁。
    source = Path.home() / ".cargo/registry"
    local = root / "cargo/registry"
    index = Path("index") / INDEX
    cache = Path("cache") / INDEX
    (local / index).mkdir(parents=True)
    (local / cache).mkdir(parents=True)
    shutil.copyfile(source / index / "config.json", local / index / "config.json")
    for package in dependencies(packages(root / "Cargo.lock")):
        check(deadline)
        name = package["name"]
        prefix = "3/" + name[0] if len(name) == 3 else name[:2] + "/" + name[2:4]
        entry = index / ".cache" / prefix / name
        (local / entry).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source / entry, local / entry)
        archive = cache / f"{name}-{package['version']}.crate"
        shutil.copyfile(source / archive, local / archive)
        if digest(local / archive) != package["checksum"]:
            raise Failure("checksum")


def prepare(root, case, deadline):
    frozen(root, case)
    spec = '[package]\nversion="0.1.0"\nedition="2024"\n'
    if case == "catalog":
        name = "loushang"
        registry(root, deadline)
        (root / "sdk/src/lib.rs").write_text("pub mod ai { mod catalog; pub use catalog::*; }\n")
        deps = '[dependencies]\nserde={version="1",features=["derive"]}\nserde_json="1"\nurl="2"\n'
        (root / "sdk/Cargo.toml").write_text(spec + 'name="loushang"\n' + deps)
        folder = "sdk"
    else:
        name = folder = "policy"
        (root / folder).mkdir()
        (root / "policy/Cargo.toml").write_text(spec + 'name="policy"\n[lib]\npath="lib.rs"\n')
        src = root / "policy/lib.rs"
        literal = "true" if case == "candidate" else "false"
        src.write_text("pub fn allowed()->bool{" + literal + "}")
        os.utime(src, (1, 1))
    (root / "Cargo.toml").write_text(
        spec + 'name="client"\n[[bin]]\nname="client"\npath="main.rs"\n[dependencies]\n'
        + name + '={path="' + folder + '"}\n')
    (root / "run").mkdir()


def inputs(root):
    paths = [root / name for name in ("Cargo.lock", "Cargo.toml", "main.rs")]
    for folder in ("sdk", "policy"):
        paths.extend(p for p in (root / folder).rglob("*") if p.is_file())
    return {str(p.relative_to(root)): digest(p) for p in paths}


def verify_lock(root):
    # 由固定 Cargo 版本从主仓锁裁剪，保留经核实的完整锁摘要。
    expected = ("8de59748fc831d18df9f538d6ba724bf9d5b5d2af403c15b2c979f01c586930a"
                if (root / "sdk").exists() else
                "86c83da8ea3bcc8938db627f597bb407cc6eda220583f1a51639251e4e3f2365")
    if digest(root / "Cargo.lock") != expected:
        raise Failure("lock")


def artifact(items, root, kind, name, source, manifest):
    item, = [i for i in items if i["target"]["name"] == name]
    target = item["target"]
    package = (root / manifest).parent
    suffix = "0.1.0" if package.name == name else name + "@0.1.0"
    if (item["package_id"] != f"path+{package.as_uri()}#{suffix}"
            or target["kind"] != [kind] or item["features"]
            or target["src_path"] != str(root / source)
            or item["manifest_path"] != str(root / manifest)
            or item["profile"]["test"] or item["profile"]["opt_level"] != "0"):
        raise Failure("identity")
    paths = [Path(p).resolve(strict=True) for p in item["filenames"]]
    if any(not p.is_relative_to(root / "target") for p in paths):
        raise Failure("outside")
    if kind == "lib":
        path, = [p for p in paths if p.suffix == ".rlib"]
    else:
        path, = paths
        if str(path) != item["executable"]:
            raise Failure("program")
    return str(path.relative_to(root))


def diagnostic(rows):
    for row in rows:
        msg = row.get("message", {})
        if msg.get("level") != "error" or not msg.get("code"):
            continue
        for span in msg["spans"]:
            if span["is_primary"] and span["file_name"] == "main.rs":
                return dict(code=msg["code"]["code"], file="main.rs", line=span["line_start"])
    return None


def artifacts(record, root, data):
    rows = [json.loads(line) for line in data.splitlines()]
    if record["build"]:
        record["compiler"] = diagnostic(rows)
        raise Failure("exit")
    items = [row for row in rows if row["reason"] == "compiler-artifact"]
    if not rows[-1].get("success") or any(i["fresh"] for i in items):
        raise Failure("cold")
    if record["case"] == "catalog":
        lib = ("loushang", "sdk/src/lib.rs", "sdk/Cargo.toml")
    else:
        lib = ("policy", "policy/lib.rs", "policy/Cargo.toml")
    record["fresh"] = {i["target"]["name"]: i["fresh"] for i in items
                       if i["target"]["name"] in (lib[0], "client")}
    record["library"] = artifact(items, root, "lib", *lib)
    record["program"] = artifact(items, root, "bin", "client", "main.rs", "Cargo.toml")
    return {name: digest(root / name) for name in (record["library"], record["program"])}

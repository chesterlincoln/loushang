"""Export a trusted local Codex question server profile without copying credentials."""

import json
import os
from pathlib import Path
import sys
import tomllib


def export(name, target):
    if name not in ("deepseek", "kimi"):
        raise ValueError("未知服务")
    codex = Path(os.environ.get("CODEX_HOME", Path.home() / ".codex"))
    with (codex / "config.toml").open("rb") as f:
        server = tomllib.load(f)["mcp_servers"][name]
    args = server["args"]
    if (
        len(args) != 2
        or args[0] != "-I"
        or not Path(args[1]).is_absolute()
        or Path(args[1]).name != "server.py"
    ):
        raise ValueError("需要本地 Python 问答服务的 -I /绝对路径/server.py 配置")
    with Path(args[1]).with_name("service.toml").open("rb") as f:
        settings = tomllib.load(f)
    if server["env_vars"] != [settings["key_env"]]:
        raise ValueError("请核对服务的凭证变量名")
    profile = {k: server[k] for k in ("command", "cwd", "args")}
    profile.update({k: settings[k] for k in ("key_env", "model", "base_url")})
    profile.update(server=name, tool="ask_" + name)
    with os.fdopen(
        os.open(target, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600), "w"
    ) as f:
        json.dump(profile, f, sort_keys=True)
    return profile


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("用法：python3 scripts/mcp_profile.py deepseek|kimi 新配置.json")
    export(sys.argv[1], sys.argv[2])

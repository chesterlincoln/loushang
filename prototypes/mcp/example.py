"""Create an offline MCP profile in a new, private directory."""

import json
from pathlib import Path
import sys
import tempfile


def profile(directory, mode="normal"):
    path = directory / "lab.json"
    path.write_text(
        json.dumps(
            {
                "server": "lab",
                "tool": "ask",
                "model": "demo",
                "base_url": "https://lab.example.org/v1",
                "command": sys.executable,
                "args": [
                    "-I",
                    str(Path(__file__).with_name("server.py").resolve()),
                    mode,
                ],
                "cwd": str(directory),
                "key_env": "LAB_API_KEY",
            }
        )
    )
    path.chmod(0o600)
    return path


if __name__ == "__main__":
    print(profile(Path(tempfile.mkdtemp())))

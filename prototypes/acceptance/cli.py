"""In-memory model of just the acceptance driver's public selection rule."""

import sys
import re

args = sys.argv[1:]
if args == ["exercise"]:
    request = ["--exercise"]
elif (
    len(args) == 3
    and args[:2] == ["live", "--model"]
    and re.fullmatch(r"[\w.-]+(:[\w.-]+){2}", args[2], re.ASCII)
):
    request = args[1:]
else:
    sys.exit(2)
launch = globals().get("launch", print)
launch("loushang", ["cli", *request])

#!/bin/sh
# Use a dedicated display and clipboard. Only synthetic workspaces.
set -eu
export PYTHONDONTWRITEBYTECODE=1
export GDK_BACKEND=x11 GSETTINGS_BACKEND=memory GIO_USE_VFS=local
export WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR
unset WAYLAND_DISPLAY
exec xvfb-run -a -s '-screen 0 1280x900x24 -nolisten tcp' dbus-run-session -- python3 "$(dirname "$0")/desktop.py" "$@"

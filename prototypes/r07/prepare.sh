#!/bin/sh
# 借用 G04 的隔离下游骨架，SDK 源码整体取自含退出确认的基线。
set -eu
base=b707ab453
git diff --exit-code 37c924ea3 "$base" -- Cargo.lock Cargo.toml data
d=$(sh prototypes/g04-ai/prepare.sh)
echo "$d"
mv "$d/sdk/src/ai" "$d/baseline"
git archive "$base" src/ai > "$d/sdk.tar"
tar xf "$d/sdk.tar" -C "$d/sdk"

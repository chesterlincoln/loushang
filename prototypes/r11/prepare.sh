#!/bin/sh
# 从仓库根目录运行。只取固定提交的 AI、Agent 与其构建输入。
set -eu
umask 077
dir=$(mktemp -d "${TMPDIR:-/tmp}/r11.XXXXXXXX")
mkdir -p "$dir/sdk" "$dir/src" "$dir/tests" "$dir/examples"
git archive -o "$dir/base.tar" da19cceccf1bf0bc5c205f6bd4bc5b1d4874eaa2 \
    src/ai src/agent Cargo.toml Cargo.lock data/models.json data/lab.json data/route.json
tar xf "$dir/base.tar" -C "$dir/sdk"
cd "$dir"
cp sdk/Cargo.lock .
cp sdk/Cargo.toml base.toml
awk '/^\[dependencies\]/ {deps=1;print;next}
    !deps {print;next}
    /^\[/ {exit}
    /^(serde|serde_json|url|async-trait|jsonschema|tokio|tokio-util|uuid|base64|reqwest) =/ {
        if ($1=="tokio") gsub(/, "(process|signal)"/,"")
        print
    }' base.toml > sdk/Cargo.toml
printf '#![forbid(unsafe_code)]\npub mod ai;\npub mod agent;\n' > sdk/src/lib.rs
cat > Cargo.toml <<'TOML'
[package]
name = "desk"
version = "0.0.0"
edition = "2024"

[dependencies]
loushang = { path = "sdk" }
async-trait = "0.1"
serde_json = "1"
tokio = { version = "1", features = ["macros","rt"] }
TOML
touch src/lib.rs
echo "$dir"

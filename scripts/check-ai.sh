#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
echo 'f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247  data/models.json' | sha256sum --check

tests="
catalog catalog_composition catalog_inputs controls deadlines endpoint_details excerpts history_binding identity_r2 invocation lifecycle model_defaults model_layers observe outbound preflight request_headers request_preflight response_json response_media response_receipt retry routes sdk tool_events usage usage_queue"
examples="
authentication deadlines endpoint_details extend_catalog history_binding interrupted_stream live media_preview model_defaults model_layers observe outbound preview reasoning request_headers response_media response_receipt resume_text retry sdk select_model stop_reason stream structured tool_events tool_preview usage"

if [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != "--isolated" ]; }; then
    echo '用法  sh scripts/check-ai.sh [--isolated]' >&2
    exit 2
fi

if [ "$#" -eq 1 ]; then
    root=$(pwd -P)
    # 实验在新目录中运行。Cargo 的目标目录也须与主工程隔离。
    work=$(mktemp -d "${TMPDIR:-/tmp}/loushang-ai.XXXXXXXXXX")
    trap 'cd "$root" && rm -rf -- "$work"' EXIT
    mkdir "$work/src" "$work/tests" "$work/examples" "$work/data"
    cp -R src/ai "$work/src/"
    printf '%s\n' '#![forbid(unsafe_code)]' 'pub mod ai;' > "$work/src/lib.rs"
    cp data/models.json data/lab.json data/route.json "$work/data/"
    cp Cargo.lock "$work/"
    # 白名单取用仓库依赖版本。独立包不启用进程和信号处理。
    awk '
        /^\[package\]$/ { package_section = 1 }
        /^\[dependencies\]$/ { package_section = 0; deps = 1; print; next }
        /^\[/ && deps { exit }
        package_section { print; next }
        deps && /^(serde|serde_json|url|async-trait|jsonschema|tokio|tokio-util|uuid|base64|reqwest) =/ {
            if ($1 == "tokio") { gsub(/, "(process|signal)"/, "") }
            print
        }
    ' Cargo.toml > "$work/Cargo.toml"
    for name in $tests; do cp "tests/$name.rs" "$work/tests/"; done
    for name in $examples; do cp "examples/$name.rs" "$work/examples/"; done
    cd "$work"
    export CARGO_TARGET_DIR="$PWD/target"
    platform=$(rustc -vV | sed -n "s/^host: //p")
    cargo metadata --offline --format-version 1 --filter-platform "$platform" > /dev/null
    # 裁剪依赖后 Cargo 会重写临时锁。允许减包，不允许悄悄改版或换源。
    python3 - "$root/Cargo.lock" Cargo.lock <<'PY'
import sys
import tomllib

def packages(path):
    with open(path, "rb") as file:
        return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in tomllib.load(file)["package"]}

original, isolated = map(packages, sys.argv[1:])
if not isolated or not isolated <= original:
    sys.exit("独立工程中的依赖与主锁文件不一致")
print(f"已核对独立工程 {len(isolated)} 个包，主工程 {len(original)} 个包")
PY
    cargo check --frozen --all-targets
fi

cargo fmt --all -- --check
cargo clippy --frozen --lib --tests --examples -- -D warnings
cargo test --frozen --lib ai::
set --
for name in $tests; do set -- "$@" --test "$name"; done
cargo test --frozen "$@"
for name in $examples; do cargo run --frozen --example "$name"; done

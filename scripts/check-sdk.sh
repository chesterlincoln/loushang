#!/bin/sh
# 由 check-ai.sh、check-agent.sh 或 check-harness.sh 载入。
set -eu
client=
if [ "$sdk" = harness ]; then
    client=tool-consumer
    files="tests/tools.rs examples/tools.rs"
    source_dir=scripts/tool-consumer
elif [ "$sdk" = agent ] && [ "$#" -eq 1 ] && [ "$1" = --consumer ]; then
    client=desk
    files="src/offline.rs tests/contract.rs examples/desk.rs"
    source_dir=scripts/agent-consumer
elif [ "$sdk" = ai ] && [ "$#" -eq 1 ]; then
    case "$1" in
        --responses)
            client=receive-lab
            files="run.py wire.py tests/matrix.rs tests/attempts.rs examples/read.rs"
            source_dir=scripts/response-matrix
            ;;
        --readiness)
            client=readiness
            files="tests/readiness.rs tests/matrix.txt examples/readiness.rs"
            source_dir=scripts/readiness
            # 只有最终报告写入原标准输出。校验、编译与测试信息交给标准错误。
            exec 3>&1 >&2
            ;;
    esac
fi

echo 'f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247  data/models.json' | sha256sum --check

if [ -n "$client" ]; then
    tests=
    examples=
    set -- --isolated
fi
if [ "$#" -gt 1 ] || { [ "$#" -eq 1 ] && [ "$1" != "--isolated" ]; }; then
    options=--isolated
    if [ "$sdk" = agent ]; then options="--isolated|--consumer"; fi
    if [ "$sdk" = ai ]; then options="--isolated|--responses|--readiness"; fi
    echo "用法  sh scripts/check-$sdk.sh [$options]" >&2
    exit 2
fi

if [ "$#" -eq 1 ]; then
    unset CDPATH
    root=$(pwd -P)
    # 实验在新目录中运行。Cargo 的目标目录也须与主工程隔离。
    work=$(mktemp -d "${TMPDIR:-/tmp}/loushang-$sdk.XXXXXXXXXX")
    work=$(cd "$work" && pwd -P)
    trap 'cd "$root" && rm -rf -- "$work"' EXIT
    mkdir "$work/src" "$work/tests" "$work/examples" "$work/data"
    cp -R src/ai "$work/src/"
    echo '#![forbid(unsafe_code)]' > "$work/src/lib.rs"
    if [ "$sdk" = agent ] || [ "$sdk" = harness ]; then
        cp -R src/agent "$work/src/"
        echo 'pub mod agent;' >> "$work/src/lib.rs"
    fi
    if [ "$sdk" = harness ]; then
        cp -R src/foundation src/harness "$work/src/"
        printf 'pub mod foundation;\npub mod harness;\n' >> "$work/src/lib.rs"
    fi
    echo 'pub mod ai;' >> "$work/src/lib.rs"
    cp data/models.json data/lab.json data/route.json "$work/data/"
    cp Cargo.lock "$work/"
    # 白名单取用仓库依赖版本。独立包不启用进程和信号处理。
    awk -v sdk="$sdk" '
        /^\[package\]$/ { package_section = 1 }
        /^\[dependencies\]$/ { package_section = 0; deps = 1; print; next }
        /^\[/ && deps { exit }
        package_section { print; next }
        sdk == "harness" && deps && /^(getrandom|rustix|sha2|tempfile) =/ {
            if ($1 == "rustix") { sub(/,"event"/, "") }
            print
        }
        deps && /^(serde|serde_json|url|async-trait|jsonschema|tokio|tokio-util|uuid|base64|reqwest) =/ {
            if ($1 == "tokio") { gsub(/, "(process|signal)"/, "") }
            if (sdk == "harness" && $1 == "tokio") {
                sub(/rt-multi-thread/, "rt")
                gsub(/, "(io-util|net)"/, "")
            }
            print
        }
    ' Cargo.toml > "$work/Cargo.toml"
    # 从实际生成的清单核实白名单，原文件的排版变化不得偷偷扩大 feature。
    python3 - "$work/Cargo.toml" "$sdk" <<'PY'
import sys
import tomllib

with open(sys.argv[1], "rb") as source:
    manifest = tomllib.load(source)
deps = manifest["dependencies"]
allowed = {"serde", "serde_json", "url", "async-trait", "jsonschema", "tokio",
           "tokio-util", "uuid", "base64", "reqwest"}
expected = {"macros", "rt-multi-thread", "sync", "time", "io-util", "net"}
if sys.argv[2] == "harness":
    allowed.update({"getrandom", "rustix", "sha2", "tempfile"})
    expected = {"macros", "rt", "sync", "time"}
    if set(deps["rustix"]["features"]) != {"fs", "process"}:
        sys.exit("独立工程的 rustix features 与预期不符")
if set(manifest) != {"package", "dependencies"} or set(deps) != allowed:
    sys.exit("独立工程的直接依赖清单与预期不符")
if set(deps["tokio"]["features"]) != expected:
    sys.exit("独立工程的 tokio features 与预期不符")
print("已核对独立工程的直接依赖和 tokio features")
PY
    # 只让 AI 契约测试控制虚拟时间，保持运行时依赖不变。
    if [ "$sdk" = ai ] && [ -z "$client" ]; then
        cat >> "$work/Cargo.toml" <<'TOML'
[dev-dependencies]
tokio = { version = "1", features = ["test-util"] }
TOML
    fi
    for name in $tests; do cp "tests/$name.rs" "$work/tests/"; done
    for name in $examples; do cp "examples/$name.rs" "$work/examples/"; done
    if [ -n "$client" ]; then
        mkdir "$work/client"
        cp Cargo.lock "$work/client/"
        for file in Cargo.toml src/lib.rs $files; do
            mkdir -p "$work/client/$(dirname "$file")"
            cp "$source_dir/$file" "$work/client/$file"
        done
    elif [ "$sdk" = ai ]; then
        mkdir "$work/examples/attempt_guard"
        cp examples/attempt_guard/permit.rs examples/attempt_guard/shutdown.rs "$work/examples/attempt_guard/"
        mkdir "$work/examples/session_switch"
        cp examples/session_switch/host.rs examples/session_switch/local.rs "$work/examples/session_switch/"
    else
        mkdir "$work/examples/agent_bulletin"
        cp examples/agent_bulletin/mod.rs "$work/examples/agent_bulletin/"
        mkdir "$work/examples/agent_late_outcome"
        cp examples/agent_late_outcome/host.rs examples/agent_late_outcome/offline.rs "$work/examples/agent_late_outcome/"
    fi
    cd "$work"
    if [ -n "$client" ]; then cd client; fi
    # Cargo 的中间产物目录可单独配置，必须随本次 target 一起隔离。
    export CARGO_TARGET_DIR="$PWD/target"
    export CARGO_BUILD_BUILD_DIR="$CARGO_TARGET_DIR"
    platform=$(rustc -vV | sed -n "s/^host: //p")
    cargo metadata --offline --format-version 1 --filter-platform "$platform" > /dev/null
    # 裁剪依赖后 Cargo 会重写临时锁。允许减包，不允许悄悄改版或换源。
    python3 - "$root/Cargo.lock" Cargo.lock "$client" <<'PY'
import sys
import tomllib

def packages(path):
    with open(path, "rb") as file:
        return {(p["name"], p["version"], p.get("source"), p.get("checksum"))
                for p in tomllib.load(file)["package"]}

original, isolated = map(packages, sys.argv[1:3])
if sys.argv[3]:
    isolated.remove((sys.argv[3], "0.1.0", None, None))
if not isolated or not isolated <= original:
    sys.exit("独立工程中的依赖与主锁文件不一致")
print(f"已核对独立工程 {len(isolated)} 个包，主工程 {len(original)} 个包")
PY
    case "$client" in
        tool-consumer|desk)
            # 由调用者继续在同一隔离目录内验收。
            return 0
            ;;
        receive-lab)
            python3 -IBu run.py
            exit
            ;;
        readiness)
            cargo fmt --all -- --check
            cargo clippy --frozen --all-targets -- -D warnings
            cargo test --frozen
            cargo run --frozen --example readiness >&3 3>&-
            exit
            ;;
    esac
    cargo check --frozen --all-targets
fi

cargo fmt --all -- --check
cargo clippy --frozen --lib --tests --examples -- -D warnings
cargo test --frozen --lib "$sdk::"
set --
for name in $tests; do set -- "$@" --test "$name"; done
cargo test --frozen "$@"
for name in $examples; do cargo run --frozen --example "$name"; done
if [ "$sdk" = agent ]; then cargo run --frozen --example agent -- --observe; fi

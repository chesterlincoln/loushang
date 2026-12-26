#!/bin/sh
# Linux, from the project root, after cargo fetch --locked.
set -eu
root=$(pwd -P)
work=$(mktemp -d "${TMPDIR:-/tmp}/ls-layers.XXXXXXXX")
trap 'cd "$root" && rm -rf -- "$work"' EXIT
work=$(cd "$work" && pwd -P)
export CARGO_TARGET_DIR="$work/target"

timeout -k 10 900 rustc --edition 2024 --test prototypes/coding/main.rs -o "$work/test"
timeout -k 3 20 "$work/test"
timeout -k 10 900 rustc --edition 2024 prototypes/coding/main.rs -o "$work/journey"
timeout -k 3 20 "$work/journey"

check_result() {
    final=$(tail -n 1 "$2") || return 1
    case "$1" in
        stream) test "$(cat "$2")" = '你好，Loushang
deepseek:openai-completions:deepseek-v4-pro · openai-completions · Complete
语言 "zh"';;
        agent) test "$(cat "$2")" = '图书馆 09:00 开门。
Report { turns: 2, tools: 1, exit: Complete }';;
        governance) test "$(cat "$2")" = '已记录 #3
只读模式拒绝 清空便签 "周五归还图书"
已记录 #4
用户拒绝了本次操作，当前便签 周五归还图书';;
        workspace) test "$final" = Passed && test "$(grep -Ex 'Failed|Passed|Timeout|Cancelled' "$2")" = "$(printf 'Failed\nPassed')";;
        coding)
            test "$(grep -c '^Work {' "$2")" = 1 || return 1
            test "$final" = 'Work { method: "repair.v1", begin: 1, changes: [11], baseline: Some(7), check: Some(15), stage: Verified }' || return 1
            python3 - "$2" <<'PYTHON'
import json
import re
import sys

with open(sys.argv[1], encoding="utf-8") as source:
    events = [line.split(" ", 1) for line in source if line.startswith(("verify ", "write "))]
if [op for op, _ in events] != ["verify", "write", "verify"]:
    sys.exit(1)
before, edit, after = (json.loads(body) for _, body in events)
if not (before["event"] == after["event"] == "Checked" and edit["event"] == "Written"
        and all(x["method"] == "repair.v1" for x in (before, edit, after))
        and before["passed"] is False and after["passed"] is True and "passed" not in edit
        and before["output"].splitlines()[:1] == ["Failed"]
        and after["output"].splitlines()[:1] == ["Passed"]
        and all(isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value)
                for value in (edit["input"], edit["output"]))
        and before["input"] == edit["input"] != edit["output"] == after["input"]):
    sys.exit(1)
PYTHON
            ;;
        reading_room) test "$(cat "$2")" = '书目查询记录可读，控制权已交接';;
        apphost) test "$final" = '#6 Complete' && test "$(grep '^#' "$2")" = '#1 修改便签
#2 请求使用 1 项工具
#3 repair.v1 · write
#4 已拒绝
#5 已收到拒绝，便签未修改
#6 Complete';;
        *) return 1;;
    esac
}

# A zero exit status alone did not distinguish failed verification.
echo 'Work { stage: Changed }' > "$work/stale"
if check_result coding "$work/stale"; then exit 1; fi

consumer() (
    name=$1
    shift
    echo "[$name] $*"
    dir="$work/$name"
    mkdir -p "$dir/src" "$dir/examples"
    cp Cargo.lock "$dir/"
    sed -E '/^(hyper|hyper-util|http-body-util|crossterm|unicode-width|clap) =/d; /^\[features\]/,$d' Cargo.toml > "$dir/Cargo.toml"
    cp -R data "$dir/"
    echo '#![forbid(unsafe_code)]' > "$dir/src/lib.rs"
    for module do
        cp -R "src/$module" "$dir/src/"
        printf 'pub mod %s;\n' "$module" >> "$dir/src/lib.rs"
    done
    cp "examples/$name.rs" "$dir/examples/"
    cd "$dir"
    timeout -k 10 900 cargo build --quiet --offline --example "$name"
    timeout -k 3 30 "$CARGO_TARGET_DIR/debug/examples/$name" > output
    cat output
    check_result "$name" output
    cp output stale
    echo 'Work { stage: Changed }' >> stale
    if check_result "$name" stale; then exit 1; fi
    if [ "$name" = coding ]; then
        sed 's/^write {/write {"passed":true,/' output > stale
        if check_result coding stale; then exit 1; fi
        sed 's/"output":"Passed/"output":"Failed/' output > stale
        if check_result coding stale; then exit 1; fi
        sed -E '/"passed":true/!s/"input":"[0-9a-f]+"/"input":null/' output > stale
        if check_result coding stale; then exit 1; fi
    fi
    if [ "$name" = stream ]; then
        sed '2s/Complete/ToolUse/' output > stale
        if check_result stream stale; then exit 1; fi
        sed '2{p;s/Complete/ToolUse/;}' output > stale
        if check_result stream stale; then exit 1; fi
    fi
    if [ "$name" = governance ]; then
        sed '$c执行失败，当前便签 周五归还图书' output > stale
        if check_result governance stale; then exit 1; fi
        echo 'pub use crate::production::coding::Coding;' >> src/harness/mod.rs
        if timeout -k 10 900 cargo check --quiet --frozen --lib 2> diagnostics; then
            exit 1
        else
            test "$?" -eq 101
        fi
        cat diagnostics
        grep -Fq 'error[E0433]' diagnostics
        grep -Fq 'crate::production::coding::Coding' diagnostics
    fi
)

consumer stream ai
consumer agent ai agent
consumer governance ai agent foundation harness
consumer workspace hosting
consumer coding ai agent foundation harness hosting production
consumer reading_room ai agent foundation harness apphost
consumer apphost ai agent foundation harness hosting production apphost

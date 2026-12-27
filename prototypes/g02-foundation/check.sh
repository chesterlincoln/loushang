#!/bin/sh
# 从仓库根在可信离线环境运行，TMPDIR 指向工作区外的私有绝对目录。
set -eu
root=$(pwd -P)
work=$(mktemp -d "${TMPDIR:?}/g02.XXXXXXXX")
echo "$work"
export CARGO_INCREMENTAL=0 CARGO_TERM_COLOR=never
for mode in default precision rejected; do (
    mkdir -p "$work/$mode/sdk/src"
    cd "$work/$mode"
    export CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_BUILD_DIR="$PWD/target"
    cp "$root/Cargo.lock" .
    cp -R "$root/src/foundation" sdk/src/
    printf '#![forbid(unsafe_code)]\npub mod foundation;\n' > sdk/src/lib.rs
    cat > sdk/Cargo.toml <<'TOML'
[package]
name = "loushang"
version = "0.1.0"
edition = "2024"
[dependencies]
serde = "1"
serde_json = "1"
TOML
    if [ "$mode" = rejected ]; then
        printf 'use crate::ai;\nuse crate::production;\n' >> sdk/src/foundation/mod.rs
        mv Cargo.lock sdk/
        cd sdk
        if cargo check --offline --lib 2> rejected.log; then exit 1; else test "$?" = 101; fi
        grep -Fx 'error[E0432]: unresolved import `crate::ai`' rejected.log
        grep -Fx 'error[E0432]: unresolved import `crate::production`' rejected.log
        exit 0
    fi

    mkdir tests examples
    cp "$root/tests/foundation_json.rs" tests/
    cp "$root/examples/bounded_json.rs" examples/
    cat > Cargo.toml <<'TOML'
[package]
name = "consumer"
version = "0.0.0"
edition = "2024"
[dependencies]
loushang = { path = "sdk" }
TOML
    if [ "$mode" = precision ]; then
        echo 'serde_json = { version = "1", features = ["arbitrary_precision"] }' >> Cargo.toml
    fi
    cargo tree --offline -i serde_json -e features --prefix none > features.log
    cat features.log
    if grep -Fxq 'serde_json feature "arbitrary_precision"' features.log; then
        test "$mode" = precision
    else
        test "$mode" = default
    fi
    cargo test --frozen --test foundation_json > test.log
    cat test.log
    grep -q '^test result: ok. 8 passed; 0 failed; 0 ignored;' test.log
    cargo build --frozen --example bounded_json
    mkdir run
    (cd run && env -i ../target/debug/examples/bounded_json) > receipt
    cat receipt
    diff -u - receipt <<'EXPECTED'
{"checked_revision":9007199254740993}
拒绝清单，JSON DuplicateKey
拒绝清单，未知字段或修订无效
输出超限，保留原值
"文"
EXPECTED
    library=$(find target -type f -name 'libloushang-*.rlib')
    sha256sum Cargo.lock tests/*.rs examples/*.rs "$library" target/debug/examples/bounded_json
); done

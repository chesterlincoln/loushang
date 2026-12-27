#!/bin/sh
set -eu
work=$(mktemp -d "${TMPDIR:?}/selection.XXXXXXXX")
echo "$work"
cp prototypes/r31/tools.rs prototypes/r31/contract.rs prototypes/r31/example.rs "$work/"
cd "$work"
rustc --edition 2024 -D warnings --crate-type=lib tools.rs
rustc --edition 2024 -D warnings --extern tools=libtools.rlib --test contract.rs
./contract > test.log
cat test.log
grep -q '^test result: ok. 4 passed; 0 failed; 0 ignored;' test.log
rustc --edition 2024 -D warnings --extern tools=libtools.rlib example.rs
./example
printf 'use tools::apphost;\nuse tools::production;\n' > forbidden.rs
if rustc --edition 2024 --crate-type=lib --extern tools=libtools.rlib forbidden.rs 2> forbidden.log; then exit 1; fi
grep -Fx 'error[E0432]: unresolved import `tools::apphost`' forbidden.log
grep -Fx 'error[E0432]: unresolved import `tools::production`' forbidden.log
sha256sum *.rs libtools.rlib contract example

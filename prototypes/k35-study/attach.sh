#!/bin/sh
# 仅在消费脚本的临时 SDK 内执行。让跨阶段借用可 Send，不更改正式代码。
set -eu
dir="$1/src/production/coding"
mkdir -p "$dir/search"
cp "$2/inquiry.rs" "$dir/search/"
sed -i -e 's/cell::RefCell/sync::Mutex/g;s/RefCell/Mutex/g' \
  -e 's/\.get_mut()$/.get_mut().map_err(|_|Error::Io)?/' \
  -e 's/self.latest.borrow_mut()/self.latest.lock().map_err(|_|failure(Error::Io))?/' "$dir/search.rs"
printf '\nmod inquiry;\npub use inquiry::Inquiry;\n' >> "$dir/search.rs"
sed -i 's/pub use super::search::Search;/pub use super::search::{Inquiry, Search};/' "$dir.rs"
rustfmt --edition 2024 --config skip_children=true "$dir/search.rs" "$dir.rs"

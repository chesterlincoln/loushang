#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
sdk=agent
tests="agent agent_boundaries agent_cancel agent_inputs agent_monitor agent_roles agent_wait agent_late_outcome agent_batch agent_preparation"
examples="agent agent_cancel agent_inputs agent_roles agent_wait agent_late_outcome agent_batch agent_preparation"
. ./scripts/check-sdk.sh
cargo run --frozen --example agent_preparation -- --deliver

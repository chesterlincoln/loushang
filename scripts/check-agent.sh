#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
sdk=agent
tests="agent agent_boundaries agent_cancel agent_inputs agent_monitor agent_roles agent_wait agent_late_outcome agent_batch agent_preparation agent_admission agent_delivery mail"
examples="agent agent_cancel agent_inputs agent_roles agent_wait agent_late_outcome agent_batch agent_preparation agent_admission agent_delivery notice"
. ./scripts/check-sdk.sh
if [ "$client" = desk ]; then
    . "$root/scripts/agent-consumer/check.sh"
    exit
fi
cargo run --frozen --example agent_preparation -- --deliver
cargo run --frozen --example agent_admission -- --lease

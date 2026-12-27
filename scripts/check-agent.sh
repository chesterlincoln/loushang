#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
sdk=agent
tests="agent agent_boundaries agent_cancel agent_inputs agent_monitor agent_roles agent_wait agent_late_outcome agent_batch"
examples="agent agent_cancel agent_inputs agent_roles agent_wait agent_late_outcome agent_batch"
. ./scripts/check-sdk.sh

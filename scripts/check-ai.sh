#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
sdk=ai
tests="
attempt_guard catalog catalog_composition catalog_inputs catalog_shape charges controls deadlines endpoint_details excerpts history_binding http_authorization http_options identity_r2 input_gate input_privacy invocation lifecycle model_defaults model_layers observe outbound preflight pressure request_headers request_preflight report response_json response_media response_receipt retry routes sdk session_switch tool_events transmissions transport_port transport_races transport_stream usage usage_queue worker_exit"
examples="
attempt_guard authentication catalog_refresh charges deadlines endpoint_details extend_catalog history_binding http_options input_gate interrupted_stream live media_preview model_defaults model_layers observe outbound preview reauthorize reasoning report request_headers response_media response_receipt resume_text retry retry_attempts sdk session_switch select_model stop_reason stream structured tool_events tool_preview tool_roundtrip transport usage worker_exit"

. ./scripts/check-sdk.sh

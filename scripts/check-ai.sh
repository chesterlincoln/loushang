#!/bin/sh
# 从项目根目录运行。先用 cargo fetch --locked 安装构建依赖。
set -eu
echo 'f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247  data/models.json' | sha256sum --check
cargo fmt --all -- --check
cargo clippy --frozen --lib --tests --examples -- -D warnings
cargo test --frozen --lib ai::
cargo test --frozen --test catalog --test catalog_inputs --test identity_r2 --test endpoint_details --test catalog_composition --test model_layers --test model_defaults --test controls --test history_binding --test excerpts --test preflight --test response_media --test response_json --test tool_events --test response_receipt --test usage_queue --test request_preflight --test invocation --test lifecycle --test deadlines --test observe --test usage --test retry --test outbound --test request_headers --test routes
cargo run --frozen --example select_model
cargo run --frozen --example extend_catalog
cargo run --frozen --example model_layers
cargo run --frozen --example endpoint_details
cargo run --frozen --example authentication
cargo run --frozen --example model_defaults
cargo run --frozen --example reasoning
cargo run --frozen --example history_binding
cargo run --frozen --example resume_text
cargo run --frozen --example stream
cargo run --frozen --example deadlines
cargo run --frozen --example observe
cargo run --frozen --example usage
cargo run --frozen --example retry
cargo run --frozen --example preview
cargo run --frozen --example media_preview
cargo run --frozen --example response_media
cargo run --frozen --example structured
cargo run --frozen --example tool_preview
cargo run --frozen --example tool_events
cargo run --frozen --example response_receipt
cargo run --frozen --example stop_reason
cargo run --frozen --example interrupted_stream
cargo run --frozen --example outbound
cargo run --frozen --example request_headers
cargo run --frozen --example live

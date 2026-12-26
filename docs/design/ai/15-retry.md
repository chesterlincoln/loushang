# AI15 · 请求已发出但结果未知

[现状与反例](../../baseline/ai/retry.md) · [完整行为契约](../../proposals/ai-retry.md) · [独立示例](../../../examples/retry.rs) · [评审](../../reviews/ai/15-retry.md)

## 调用者

默认 max_attempts 为 1。只有明确愿意承担额外尝试时才增加到 2 或 3。即使使用多次尝试，收到 OutcomeUnknown 时也应先核对远端记录和已知用量。保留局部文本供查看，不能用它执行工具。超时、取消与格式错误也不证明服务没有执行。调用跟踪是尽力通知，不能用没有收到事件来推断没有发送。

运行 `cargo run --frozen --example retry`。这个公开 SDK 示例模拟回执丢失，允许两次尝试但只发送一次。真实本地 HTTP 传输由 `cargo test --frozen --lib http::tests::retry` 独立核对发送次数。

## 适配器迁移

以前把所有网络错误都映射到 Unavailable 的适配器应逐个检查发送及读回路径。发送前无法连接或服务明确暂不可用时可以返回 Unavailable。没有取得确认且不能排除请求已发出时返回 OutcomeUnknown。收到 HTTP 状态后读取中断不再视为未建立连接。超时优先保留 Timeout。响应完整但格式错误仍返回 Protocol。

SDK 不会自行重试准备或记录错误。适配器每次 send 最多发送一次，禁止内部重试。内置 HTTP 禁止隐式重试与重定向。保留 429、503 的既有分类，408 和其他 5xx 不再自动重发。所有判断都不能替代提供商的幂等机制。

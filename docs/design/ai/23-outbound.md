# AI23 · 在发送前核对协议和认证

[基线](../../baseline/ai/outbound.md) · [设计依据](../../proposals/ai-outbound.md) · [本地回环](../../../src/ai/http/tests/outbound.rs) · [评审记录](../../reviews/ai/23-outbound.md)

运行 `cargo run --frozen --example outbound`。该[示例](../../../examples/outbound.rs)使用占位密钥离线比较两条 Messages 绑定，只显示请求是否包含细粒度工具标志。它不验证真实服务。

1. 先从已授权的目录解析 Model。API Key 路线用 HttpAdapter::api_key，OAuth 路线用 HttpAdapter::bearer。令牌由宿主管理。切换目的地、账号或配置后重新授权并构造适配器。不能沿用同名模型的凭证。
2. 需要预览时对该适配器调用 prepare。预览是独立准备结果，调用方更改模型或上下文后需要重做。请求正文可能包含私有数据，勿完整打印。
3. 将适配器交给 CallOptions::with_adapter，再调用 complete、stream 或 complete_structured。SDK 对实际请求重新准备并冻结，Recorder 和发送端共享本次的结果。应在受信任的 Recorder 中检查即将发送的正文和非敏感头，拒绝时调用停止。认证头只在 HTTP 发送时附加。

## 映射和兼容

- Chat 按绑定选择 system 或 developer，Responses 保留 instructions，Messages 使用 system。不会发出第二条相同的系统指令。结构化约束根据绑定落在原生 Schema 或 Chat JSON 模式的附加指令，并在本地核对返回值。仅对明确声明支持的 Messages 绑定，在非流式请求的 `output_config.format` 写入约束。内置的 10 条 Messages 绑定仍关闭此能力。升级外部绑定前请核对[发送条件](45-report.md)。
- 仅当内置 Messages 绑定启用 fineGrainedTools、请求流式且至少有一个未被禁止的工具时，HttpAdapter 依据相同正文生成并复核 anthropic-beta。普通请求、空工具、ToolChoice::None 及未声明的绑定不带此标志。自适应推理不叠加交错推理标志。静态目录不能自行添加 beta 值。使用者仍须等待最终回执才可申请执行。
- 测试用本机监听器替代网络目的地，保留原路径前缀。比较 44 条绑定的 88 次工具请求、34 次结构化请求、8 次无可用工具的流式请求。假密钥逐字比对，只对头名忽略大小写。回环不验证真实账号、厂商支持、TLS 或应用层授权。

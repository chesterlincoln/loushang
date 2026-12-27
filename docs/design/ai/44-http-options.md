# R04 · 发送前确认可编码的 HTTP 选项

[基准](../../baseline/ai/r04.md) · [契约与备选方案](../../proposals/r04.md) · [设计评审](../../reviews/system/launch.md) · [消费者示例](../../../examples/http_options.rs) · [契约测试](../../../tests/http_options.rs)

## 比较候选模型

运行 `cargo run --frozen --example http_options`，离线比较四条绑定。示例不读凭证、不发请求。先检查一条短文本，再一次只换一个选项。某项显示“模型或协议不支持”时，可以保留原稿，改选绑定或参数。输出中断请以退出状态为准。

1. 用 `Catalog::resolve` 取得完整 Model。用 `capabilities()` 看图像输入、附件、温度和窗口，`defaults()` 看模型建议值。输出参数的数值上限为 `max_tokens.unwrap_or(context_window)`。建议窗口与输出数值上限都不能代表扣除输入后的余额。
2. 在实际发送前用完整请求调用 `HttpAdapter::preflight(Request { model, context, generation, streaming, schema })`。五个字段与 `Adapter::prepare` 一致。每次换模型、历史、工具、参数、流模式或输出约束，都应重新试完整组合。单项可编码不能保证组合可用。
3. 读取返回的 `ResolvedReasoning`。ProviderDefault 表示正文没写推理控制，例如自定义 Messages 绑定声明了默认 high 却没有启用 adaptive 映射。Disabled 表示明确关闭。Enabled 中的 effort 为 None 表示仅开启，有值表示写入该原生档。实际提交仍用原始 Generation，不能把默认档回填成显式要求。
4. 错误沿用 CallError。InvalidInput 请检查数值、空白缓存键、消息形状和配对。Unsupported 请核对本次模型与协议，例如 qwen3.7-plus 的目录允许关闭，但 Responses 缺少可表示关闭的 none。Limit 请检查[原始内容](10-preflight.md)、[工具和元数据](12-tools.md)及编码后的 16 MiB 上限。原始输入合规时，转义或 base64 仍可能令报文超限。多处错误只保证拒绝，不自动改档、删内容或换模型。

温度允许时显式 0 也覆盖默认值。图像与附件分别核对，内置 HTTP 不回放助手图像。Chat 不支持缓存键或保留期。Responses 可分别试键、短期 in-memory 和长期 24h。Messages 不支持键，按最后内容块试短期 5m 或长期 1h。绑定还可禁用相关选项。预检成功不保证远端接受、计费或缓存命中。

## 检查发生在哪里

- `Request::preflight` 保持严格的通用检查。模型能力或通用输入不合规时，SDK 在调用适配器前拒绝。自选 Adapter 可接受内置协议不能表达的选项，例如同一条 Chat 绑定的非空缓存键。
- [HTTP 编码器](../../../src/ai/http/prepare.rs)在通用检查后生成请求，推理分支在写入开关和原生档时直接返回决策。只有允许省略的默认值才能退回 ProviderDefault，显式要求无法编码则拒绝。最后按真实序列化字节检查上限。离线预检只返回决策，临时正文随调用释放，不从 JSON 字段推测结果。
- 本地预检为同步只读操作，编译 schema 并分配编码缓冲，仅接受可信 schema。不要记录私有正文或缓存键。操作不创建会话或授权，不检查账号、请求头、超时或提供商状态。实际 HTTP 调用先核完整绑定，再独立执行上述正文检查。即使跳过预检，编码失败也不会发送。授权、取消、配对修复和重试按原调用契约执行。

## 复验范围

`cargo test --frozen --test http_options` 使用真实 HTTP 准备和内存发送端，对照三协议的原生档、开关、默认省略、媒体、温度、缓存和输出边界。另用自选适配器验同一缓存键可成功交付，用 3 MiB 的 NUL 文本验通用检查成功、转义后超过 16 MiB 时预检和实际调用都拒绝。独立消费按[复验步骤](../../proposals/r04.md)省略设计原型的两行接入命令。实际厂商、可用令牌余额、会话选择与四端仍须单独验证。

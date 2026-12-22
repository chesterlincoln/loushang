# 核心提供商适配器契约矩阵

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md)

`loushang.ai` 仅提供协议级别的生产适配器。产品及账户场景通过模型目录路由复用这些适配器；产品特有的适配器不属于该包。

## 生产适配器

| API | 模块 | 适配器 | 协议边界 |
|---|---|---|---|
| `anthropic-messages` | `loushang.ai.protocols.anthropic_messages` | `AnthropicMessagesAdapter` | Anthropic Messages |
| `openai-completions` | `loushang.ai.protocols.openai_chat_completions` | `OpenAIChatCompletionsAdapter` | 兼容 OpenAI 的 Chat Completions |
| `openai-responses` | `loushang.ai.protocols.openai_responses` | `OpenAIResponsesAdapter` | OpenAI Responses |

这些是 `register_builtin_api_adapters` 注册的唯一适配器。
所有已注册的条目必须实现 `APIAdapter`（`api` 加上 `invoke_raw(request)`）。
负责非核心校验的适配器还可以实现 `ProviderRequestValidator.validate_request(request)`，该接口在注册时接受检查，并在 `invoke_raw(request)` 之前运行。

这三个生产适配器还实现 `PreparedRequestAdapter`：

- `prepare_request(request)` 完成模型可见的全部协议映射并返回不可变的 `PreparedModelRequest`；
- AI 运行时在每次传输尝试中等待可选的 `PreparedRequestCommitter` 完成一次提交；以及
- `invoke_prepared_raw(request, prepared)` 仅发送规范化且冻结的载荷及模型可见的协议头，再加上模型不可见的传输元数据。

同一次调用保持稳定的 `invocation_id`；重试时增加 `attempt` 的值，并重复准备和提交。如果配置了提交器，而适配器没有实现该扩展接口，则应以拒绝方式失败。没有提交器时，旧版自定义适配器保持其独立的 `invoke_raw(request)` 行为。

提交器还可以实现不依赖 Harness 的 `PreparedModelCallOutcomeRecorder`。当运行时负责的所有重试最终到达一个终态数据片段时，AI 将调用该观察器一次，传入调用标识、已完成/失败/取消的处置状态、最终用量及类型化错误数据。观察器不接收任何 Harness 类型，也不替代每次尝试的预备请求提交。不实现它的独立提交器仍受支持。

## 核心支撑模块

| 模块 | 作用 |
|---|---|
| `loushang.ai.protocols._anthropic` | 共享的 Anthropic 请求辅助函数 |
| `loushang.ai.protocols.anthropic_messages_oauth_compat` | Anthropic OAuth 兼容载荷辅助函数 |
| `loushang.ai.protocols._openai_responses` | 共享的 OpenAI Responses 转换及流解析 |
| `loushang.ai.protocols._helpers` | 共享的提供商运行时辅助函数 |

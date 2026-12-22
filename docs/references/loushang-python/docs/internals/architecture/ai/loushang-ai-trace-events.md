# Loushang AI 追踪事件

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/loushang-ai-trace-events.md)

本文定义 `loushang-ai` 提供商运行时层的追踪事件，用于日志与指标接入。事件通过 `CallOptions(trace=callable)` 回调发出，也会进入统一的可观测性追踪接收端。

追踪事件统一采用版本化信封：

```text
schema = "loushang.ai.trace.v1"
type
source
name
data
```

`type` 使用 `source:name` 形式，例如 `runtime:request`；`source` 和 `name` 由 `type` 拆分得出。

## 运行时事件

核心运行时只定义以下事件：

- `runtime:request`
- `runtime:retry`
- `runtime:error`
- `runtime:cancel`

所有运行时事件的 `data` 至少包含：

- `callId`：string，同一次 `start_provider_runtime(...)` 调用内保持一致
- `api`：string
- `provider`：string
- `endpoint`：string | null
- `model`：string | null

`runtime:request` 额外包含：

- `attempt`：int，从 1 开始
- `maxAttempts`：int
- `upstreamModel`：string，可选

`runtime:retry` 额外包含：

- `attempt`：int，下一次要执行的尝试
- `maxAttempts`：int
- `delayMs`：int
- `reason`：string
- `statusCode`：int，可选
- `requestId`：string，可选

`runtime:error` 额外包含：

- `reason`：string
- `retryable`：bool，若错误能够规范化为 `AIErrorInfo`
- `statusCode`：int，可选
- `requestId`：string，可选

`runtime:cancel` 额外包含：

- `reason`：`"cancelled"`

提供商 SDK 的载荷检查使用单独的 `sdk:*` 事件。这些事件共享相同的版本化信封和秘密信息脱敏规则，但它们是由提供商负责的载荷摘要，而非运行时生命周期事件。

## 示例

一次重试后成功的运行时追踪：

```json
{"schema":"loushang.ai.trace.v1","type":"runtime:request","source":"runtime","name":"request","data":{"callId":"c1","api":"anthropic-messages","provider":"anthropic","endpoint":"anthropic-messages","model":"claude","attempt":1,"maxAttempts":2,"upstreamModel":"claude"}}
{"schema":"loushang.ai.trace.v1","type":"runtime:retry","source":"runtime","name":"retry","data":{"callId":"c1","api":"anthropic-messages","provider":"anthropic","endpoint":"anthropic-messages","model":"claude","attempt":2,"maxAttempts":2,"delayMs":0,"reason":"service_unavailable","statusCode":503,"requestId":"req_503"}}
{"schema":"loushang.ai.trace.v1","type":"runtime:request","source":"runtime","name":"request","data":{"callId":"c1","api":"anthropic-messages","provider":"anthropic","endpoint":"anthropic-messages","model":"claude","attempt":2,"maxAttempts":2,"upstreamModel":"claude"}}
```

一次达到终态的提供商错误：

```json
{"schema":"loushang.ai.trace.v1","type":"runtime:request","source":"runtime","name":"request","data":{"callId":"c2","api":"openai-responses","provider":"openai","endpoint":"openai-responses","model":"gpt","attempt":1,"maxAttempts":1,"upstreamModel":"gpt"}}
{"schema":"loushang.ai.trace.v1","type":"runtime:error","source":"runtime","name":"error","data":{"callId":"c2","api":"openai-responses","provider":"openai","endpoint":"openai-responses","model":"gpt","reason":"authentication","retryable":false,"statusCode":401,"requestId":"req_401"}}
```

## 脱敏

追踪脱敏和 `AIErrorInfo.to_dict()` 共享同一套敏感键检测机制。
API 密钥、认证请求头、OAuth 凭据、Cookie 和刷新令牌等秘密信息均被脱敏。令牌用量核算字段，例如 `input_tokens`、`output_tokens`、`total_tokens` 和 `maxOutputTokens`，不视为秘密信息。

工具参数载荷仅生成摘要，而不是原样发出：

- `path` 可以保留
- `content` 用 `content_chars` 表示
- `command` 用 `command_chars` 表示
- 列出对象的键以供调试

## 提供商负责的扩展事件

核心运行时不定义传输、WebSocket 连接池、回退、重连、span 或追踪器框架。由提供商负责的集成可以在有需要时额外发出 `sdk:*` 或提供商特有的事件，但这些事件必须保持版本化的追踪信封及脱敏行为。

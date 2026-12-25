# AI 03 · 从模型绑定到网络协议

依据[AI 能力清单](../../baseline/ai/README.md)。用户选择模型后，普通程序沿用 complete、stream、complete_structured 和默认 CallOptions。内置 API Key 路线在首次准备时按目录顺序取非空环境变量。没有凭证直接返回 Authentication，不记录、不发送。OAuth 的登录、更新和撤销留给应用，调用方传入现有 Bearer。自定义路线必须显式提供匹配凭证，绝不回落到同名提供商的环境变量。受信进程内自定义适配器优先于内置，不给其注入凭证。

## 宿主和高级使用者

选择目录中的 Model 后，可用 HttpAdapter::api_key 或 HttpAdapter::bearer 显式绑定模型和密钥，传给 CallOptions::with_adapter。拒绝认证方式与内置声明不一致、无效头值或空密钥。绑定虚假同名端点不能改变凭证的目的地。内置地址声明的环境替换须由宿主确认后作为独立的显式路线使用。默认忽略环境代理，不跟随重定向，只连接原 HTTPS 目的地。测试以库内专用测试构造器连接临时回环服务，发布构建没有明文入口。

API 选择顺序为显式注入、内置厂商细则、协议通用映射。厂商选项仅用于内置模型。准备阶段冻结调用正文和非敏感协议头，记录后原样发送，认证在 HTTP 层单独添加。不得记录请求头中的认证、原始错误响应或重试令牌。请求大小与响应缓冲设限。认证拒绝映射 Authentication，限流和临时服务错误映射 Unavailable，错误输入和格式分别报告 InvalidInput 与 Protocol。不能把失败响应里的工具片段交给执行器。

## 验收矩阵

| 类型 | 发起请求 | 收取结果 |
| --- | --- | --- |
| Chat Completions | messages、角色、工具定义和配对结果、可用的采样与结构化参数 | 普通 choices 或 SSE 增量，处理推理、并行工具、结束原因、尾部用量和 DONE |
| Responses | instructions、input、function_call_output、工具与结构化约束 | 完整 output 或事件流。工具按 output_index 组装，以 call_id 回传。incomplete 不得伪装完成 |
| Anthropic Messages | system、messages 的有序内容块、工具和 tool_result、输出上限 | 完整 content 或消息流。处理文本、思考、输入 JSON 片段、用量及 message_stop |

每种均验证正常完整与流式、工具请求和再次采样、取消、错误响应、断流及资源上限。分别构造字节边界、中文分割、多行 SSE、纯心跳、非法 JSON、错配结束、超长输入。记录一项配置时，同时检查实际收到的请求体，验证目录中所有 44 项的准备能力与选项分歧。真实验收仅按 V04 在隔离的合成仓库执行，报告可观察的端点差异。

## 身份与演进

HttpAdapter 是单一绑定的发送端，构造时封闭实际模型、协议、地址及凭证。prepare 复查身份、地址、内置来源、上游模型名与协议。凭证只交给不可变目的地，不能通过请求体改变目的地。无凭证的已准备请求是 JSON 对象，含 body 和 headers 两个键。headers 仅容纳固定协议相关头。禁止透传任意授权头和 URL，禁止请求阶段环境变量重新解析。调用方切换目录版本时应重新明确绑定。

原型通过实际调用和主动拒绝的 Recorder 检查 44 条路线的请求形状和凭证隔离，另测自定义地址错配、认证种类和非法密钥。无需发送。用户示例只用本地虚构密钥展示如何在发送前列出三个协议的待发字段名。正式实现复验相同断言，再以本地隔离回环服务捕获 HTTP 请求验证发送字节、头、流式事件及失败行为。测试中不使用账号凭证。评审与真实 Coding 验收分开。

## 实现组织

每个 HTTP 适配器保存单个冻结目的地和敏感认证头。使用 reqwest 与 Linux 系统 TLS，禁用自动重试、代理及重定向。协议层分别转换输入与响应，只经统一输出端提交增量。完整结果按 JSON 对象解析。SSE 缓冲只保留一帧及未完成的行，单帧 1 MiB，整次响应 8 MiB，按 UTF-8 字节、换行与空行切分。结束必须有完整协议终态。网络错误仅在发送端映射为类型，丢弃原始错误串。测试在单元测试专用路径设置回环目的地，使用虚构密钥。


## 使用和验证

先运行 `cargo fetch --locked`，Linux 安装 OpenSSL 开发库及 pkg-config，执行 `sh scripts/check-ai.sh`。其中 preview 只显示请求的字段名，live 无参数时只说明用法。指定完整的内置模型 ID 后，live 才会发送固定的合成问候并产生 API 费用，不读取项目文件。举例：

```sh
cargo run --example live -- deepseek:openai-completions:deepseek-v4-pro
cargo run --example live -- moonshot:openai-completions:kimi-k3.1-pro
```

使用各自端点指定的 DEEPSEEK_API_KEY、MOONSHOT_API_KEY。不要把密钥写入命令参数、示例、日志或版本库。外部绑定通过 HttpAdapter::api_key 或 HttpAdapter::bearer 显式提供凭证。生产传输仅支持 HTTPS，不使用环境代理。计费不足和临时速率限制目前同属 Unavailable，排查时核对账户配额。调用者可通过 [API 示例](../../../examples/live.rs) 和[协议预览](../../../examples/preview.rs)对照使用。

[评审与验证](../../reviews/ai/03-transport.md)涵盖受控 HTTP 服务。尚未线上验证所有厂商的私有推理开关、缓存、结构化能力、OAuth 账户及图片输入。未实现厂商的账户管理和自动登录。

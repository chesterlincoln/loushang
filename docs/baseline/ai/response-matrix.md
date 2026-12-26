# AI35 · 从独立工程核验三协议接收结果

[接收契约候选](../../proposals/response-matrix.md) · [P01.2](../../reviews/coverage.md) · [独立 SDK](../../design/ai/26-package.md)

## 谁能确认工具提案

上游为 zhnt/loushang 的 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。以下路径相对 docs/internals。仅查现行设计和公开协议。

- architecture/subsystem.md 第 202–223 行将模型调用、流、工具声明与消息交给 AI，工具调度与执行留给上层。architecture/ai/core-provider-adapter-contract-matrix.md 第 3–18 行按 OpenAI Chat Completions、Responses 和 Anthropic Messages 划分适配器。
- architecture/ai/loushang-ai-public-api-design.md 第 238–263 行规定唯一不可逆终态，流静默结束不能成功，明确长度原因可截断，保留局部用量更新且推理不重复计算。上述材料没有规定三种线路对所有传输故障的同一错误码，也不能证明厂商接受某个请求。

## 要填的证据缺口

Rust 8c71d766a4aaa1f80c98c41ff0be3801c9b3d5d9 的 [调用契约](../../design/ai/02-invocation.md)、[HTTP](../../design/ai/03-transport.md)、[断线](../../design/ai/15-retry.md)、[用量](../../design/ai/18-usage.md)和[参数检查](../../design/ai/19-response-json.md)已有各自判据。独立使用者仍需从同一公共入口比较三种线路。面对结构正确的第一份提案和错型的第二份、完整参数后的截断或丢失终止标记，能否阻止整批误交审批？流里已经公布的用量，能否在失败后核实？如果响应体传输本身未完成，用户还能否区分本地解析错误与交付结果待查？

此前 AI30–34 分别关注内部线路与账号、事件字段、测试接收器、离线请求准备和回调撤权。这里独立使用提交版 SDK 和显式自定义 HTTPS 路由，核对跨协议的两项工具整批结果、逐次累计量、结束通知和失败后的下一次独立调用。上述候选的改动与结论均不作为前置。使用受控本机服务，不能由此关闭真实厂商、内置账号、推理选项、结构化输出、历史切换、上层授权和工具执行等缺口。

## 恢复证据的盲区

D1 在截断、断流和下一批成功中都给 a 和 b 发送 说明.md、Cargo.toml。即使已记录新调用号、两次发送和正确停因，错误复用任一旧对象也可能通过检查。此处识别的是试验无法区分两批内容，尚无 SDK 实际串用的证据。

D2 保留两个 ID 和两条断流的相同响应体前缀，分别替换普通、流式恢复成功的两份文件名。流式预览、Reply.calls 和准备送审批的值各自对照本次预期。用断流中实际收到的上一批参数，在独立消费副本里每次只回填一个位置，再比较 D1 和 D2 能否检测错误。调用 ID、来源与计数仍需核对，不能用其中任何一项推断目前看到的参数属于本次请求。

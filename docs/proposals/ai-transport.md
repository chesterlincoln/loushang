# AI 03 · 从模型绑定到网络协议

依据[AI 能力清单](../baseline/ai/README.md)。用户选择模型后，普通程序沿用 complete、stream、complete_structured 和默认 CallOptions。内置 API Key 路线在首次准备时按目录顺序取非空环境变量。没有凭证直接返回 Authentication，不记录、不发送。OAuth 的登录、更新和撤销留给应用，调用方传入现有 Bearer。自定义路线必须显式提供匹配凭证，绝不回落到同名提供商的环境变量。受信进程内自定义适配器优先于内置，不给其注入凭证。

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

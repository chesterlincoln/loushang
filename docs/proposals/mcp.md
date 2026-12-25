# M01 · 从 MCP 问答工具取得 Coding 提案

[现场](../baseline/apphost/README.md) · [目标](../V1.md#线上核验目标)

用户在四端启动参数中选择 --mcp 受信绝对路径.json，与 --model 和 --exercise 互斥。配置是用户明确授权执行的本地服务，放在工作区之外，不能由模型选择。JSON 字段 server、tool、model、base_url、command、args、cwd、key_env 描述一个使用 Chat Completions 后端的文本问答服务。后端 URL 只作模型元数据。路径为绝对路径，凭证只传指定变量，配置中不放密钥。部署者负责本地服务、配置与后端声明一致。展示 MCP 服务、工具、模型、目的地。会话绑定配置摘要，切换配置时拒绝沿用旧日志。无效配置不启动。原有显式 --model 保留为产品功能，研发和验收不走该路径。

每次采样由现有 Agent 调用注入的 AI Adapter。宿主只把已授权上下文、工具签名与配对结果编码为 question。MCP 仅返回不可信提案，一个 JSON 对象包含 tool 与 arguments 或最终 answer。适配器分配唯一调用 ID，AI 核查签名，Harness 和 Coding 独立治理。拒绝后模型看到拒绝结果，决定下一步。结果不执行任意脚本。无原生流式时用完整模式，不能伪造增量。工具错误、错配、截断、多答案、未知工具或无效参数均不能产生写入。无自动降级、重试或兜底回答。

每轮仅启动一个受信 stdio 服务进程。依照 MCP 2025-06-18 [生命周期](https://modelcontextprotocol.io/specification/2025-06-18/basic/lifecycle)、[传输](https://modelcontextprotocol.io/specification/2025-06-18/basic/transports)和[工具](https://modelcontextprotocol.io/specification/2025-06-18/server/tools)，初始化、通知、工具发现和调用均检查版本、能力与身份。只支持单页工具列表和一个文本块。请求有限，单行响应最多 1 MiB。单次 180 秒，超时、取消、协议失败释放子进程，stderr 及原始错误不向前端转发。无反向请求和服务端授权。后端用量未知。重启只复用已提交历史，不能恢复上次批准。

原型用模拟 stdio 服务和最小调用者预演握手、请求、建议以及拒绝后再采样。正式版用相同服务从真实二进制复验，补查异常、撤销与配置切换。示例从用户角度提供一份本地问答配置和合成仓库，不依赖在线凭证。线上仅经已配置的 DeepSeek、Kimi MCP，各用新目录独立修复和复核。

# P01.2 与 P01.3 · 历史推理的来源

lane/gui@0ab5bc1c26d9 的 architecture/ai/domain-model.md 区分完整名称、绑定端点和响应来源。loushang-ai-public-api-design.md 规定调用使用已绑定的模型，协议配置含 assistant_reasoning_content。上游公开文档未规定被项目替换后同名模型的推理迁移规则。Rust 按 R2 的切换隔离要求和[原 AI 基准](README.md)独立确定更严格的边界。

9523250ba 的 Reply 携带 ModelId，不含生效来源。http/prepare.rs 在三元组相同且协议支持时编码推理。受控实验将项目自定义模型命名为同一个内置三元组，离线 Adapter 给出含合成推理标记的回答，移除覆盖后将该回复交给内置 HttpAdapter 准备后续请求。地址已变，但生成的 body 仍含 reasoning_content。只在内存检查，没有发送或使用真实凭证。作为产品发布阻断项跟踪。

Harness 的 history 仅恢复完成轮次的可见文本，不恢复私有推理。当前实验覆盖独立 SDK 使用者把完整 Reply 放回会话的路径，不能推断已有客户端发生了线上泄漏。凭证约束只阻止旧适配器与新配置错配，无法阻止新适配器收到旧回复。

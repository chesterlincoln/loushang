# AI27 · 同一次尝试的两个视图

[外部契约](../../proposals/ai-input.md) · [评审](../../reviews/ai/27-input.md)

P01.2、P01.3、P03.1。用户在工具返回后继续任务。若供应方重试，宿主需要核实每次尝试准备送出什么、使用哪份路由和历史，以及最终是否有结果。仅凭最初的用户输入或成功后的响应无法作答。

- 核对 zhnt/loushang 的 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，依据 docs/internals/architecture/harness 下 session-model-call-closure-boundary.md 的 Per-Sampling Committer 和 model-input-persistence-capacity-recovery.md 的 Decision Summary。设计要求每次采样在上下文和工具投影后建立提交者。先冻结逻辑输入和供应方请求，逐次持久提交、复查取消、再发出；同一逻辑调用重试递增，最终结果单记。仅核设计，未查上游实现、测试或示例。
- Rust 0b3fe5f5b 的 [AI02](../../design/ai/02-invocation.md)、[AI16](../../design/ai/16-observation.md) 与 src/ai/invoke/{mod,runtime,validate}.rs。记录点已有调用号、尝试号、三段模型身份和 JSON 正文，缺失完整 Model 和交给适配器的实际逻辑视图。调用前复制用户 Context 无法证明配对修整、推理隔离后的内容，不能用同名 Model 推断地址。Agent 和 Harness 不应重新实现转换。
- 本节点补齐 SDK 记录点，覆盖普通、流、结构化、重试及否决。Harness 仍需独立验证逐采样绑定、外发许可、持久提交、容量、终局和恢复。不把准备事实当发送、授权或执行凭据。历史记录器只要正文，必须保持原有调用方式、次数和否决权。业务事实不能进入跟踪队列。

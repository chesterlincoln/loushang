# HA02 · 会话如何处理工具配对选项

[准入提案](../../proposals/pairing-policy.md) · [问题来源](../../reviews/harness/preparation-gate.md) · [P01–03、P07](../../PRODUCT.md)

受信宿主可能复用 AI 客户端参数启动会话。用户需要知道哪些工具已经执行、哪些被拒绝、哪些还须核实。请求前删除孤立的工具消息不能回答这些问题。记录器看到的又是 AI 预检后的输入。若会话层默许删除，记录器无法据此证明原始批次完整。

## 上游依据

核对 zhnt/loushang 干净的 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，路径相对 `docs/internals/`。阅读了战略、产品术语及架构职责，参考摘编仅作对照。根据公开文档可确定以下边界。

- `architecture/architecture-overview.md` 第 22–24、71–82 行和 `architecture/subsystem.md` 的 AI、Agent、Harness 三节把工具消息语义、唯一执行循环、会话与上下文治理分开。`architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` 第 53–79 行允许逐次装配模型参数。
- `architecture/ai/loushang-ai-public-api-design.md` 中 Context And Capability Validation 要求工具调用与结果默认严格配对，修复需明示并给出诊断。该约束属于 AI 接口。上述文档未规定 Rust 式 Turn 传入修复选项时会话应如何返回。未据此断言 Python 具体实现或两版互通。未读取 Python 实现、测试及示例。

## Rust 现状与缺口

以 `1ea8fcbeedc01813feb72a44d4d81d6a544acf68` 为准，行号对应提交原件。未合入的写者核验、输入提交等并行改动不作前置。

1. [AI12](../../design/ai/12-tools.md) 第 7–9、35 行允许 SDK 对调用者拥有的历史显式使用 `Pairing::DropUnpaired`。成功看 `Reply.repairs`。在 `src/ai/invoke/validate.rs` 第 19–48 行，修复发生在发出请求前。严格模式有孤项即拒绝，直接预检也始终严格。修复不产生授权或工具结果。
2. [治理](../../design/harness/02-governance.md) 第 11–12、29 行承诺严格配对，本轮只回填已提交结果，历史另选成功问答摘录。[采样](../../design/harness/17-sampling.md) 要求逐次绑定，受理前已拒绝双记录器。[会话](../../design/harness/01-session.md) 的未决执行仍须原执行方核实。历史投影排除未配对记录与删改本轮工具消息是两种操作。
3. HA02 缺口位于 `src/harness/runtime.rs`。Turn 的 options 暴露全部 AI 选项，两个入口受理时未核对 pairing，`Driver::prepare` 第 232–245 行重建选项时漏掉该字段，碰巧由 AI 默认值恢复严格。即使调用方明确要求修复也可能写入 Begin、执行并返回正常报告，重放时甚至绕过 prepare。这里确认的是未报告选项冲突，未发现旧版已经删除工具或重发未决动作的证据。按[提案](../../proposals/pairing-policy.md)用有效空会话和离线适配器区分旧版与候选。
4. `src/launcher.rs` 第 278–281 行使用默认选项或只替换适配器。当前仓库未找到给 Run 配置修复模式的生产路径。外部嵌入者可以构造该值。`src/apphost/service.rs` 第 120–170、247–290、294–328 行还会收下外部 Turn。Client::send 会先保留操作号并返回已受理，drive 将外层启动失败统一映射为记录故障，故障后丢弃 worker。此路径需要在 AppHost 装配时拒绝不支持的配置并单独验证，不应让用户反复重开会话。HA02 仅验证直接调用 Run 的宿主，保留 P07/P08 联调缺口。

# HR13 · Agent 取到补充以后，下一次模型调用看到什么

[输入依据](queue.md) · [Agent 交付](../agent/continuous-delivery.md) · [本次候选](../../proposals/steering-context.md)

按 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 复核 docs/internals/architecture/harness/application-input-runtime-boundary.md 第 5–23 行及 agent/README.md 第 130–136 行。队列与提交者的责任不同。正文有唯一持久提交者，补充优先于后续。上游没有规定必须采用哪种 Rust 文件布局。R2 的持续要求是用户能区分排队、实际进入上下文、调用和执行。

在 32218a6e8 的 AI、Agent 与会话 SDK 上，受信宿主把“周三”“东馆”排给首条“归还”。如果只实现 prepare 和 commit，使用 Host 的默认空取件，完整回复后返回 Complete，仅一次请求到达离线适配器。已有 [队列](../../design/harness/11-queue.md) 保留两项但不交付。Agent 符合既定职责，缺口在于宿主没有把输入与下一轮调用相连。另一个 [取件方案](staging.md) 仅保留选择凭据，仍需处理选择后到提交前崩溃。本次独立比较更小的文字场景，验证同一写者把选择和进入上下文合成一次确认的可能性。两个候选均未放行。

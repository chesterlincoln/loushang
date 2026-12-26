# HC02 · 单批缩减和取消

[前置装配](packing.md) · [对外契约](../../proposals/context-reduction.md) · [评审](../../reviews/harness/reduction.md)

依据 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，限 docs/internals/architecture 下的设计。未读取 Python 测试与示例。

- harness/context-compaction-journal-foundations.md 的 Compaction Model 要求把计划、缩减、再次装配和提交分开。通用实现保留完整组，支持最近窗口及单次滚动摘要，明确处理旧摘要、容量、取消、缩减失败和超额。一个协调器只承接一个活动请求，不直接调用模型。
- harness/agent-transcript-maintenance-boundary.md 由可选 Agent 适配层管理真实消息计量、检查点过期、事件时序、分支摘要、重试和溢出保护。harness/summary-evaluation-boundary.md 将结构与资源核对独立于生成。coding/loushang-coding-compaction-policy.md 给出面向 Coding 的保留量与触发策略。这些职责不能下沉到中立规划器。
- Rust HC01 能核对观测、按完整组装配和报告省略，但不能负责缩减或决定存储点。真实用户任务会跨过较早的大工具响应，新的请求和最近工具结果仍须成对保留。结束、取消、另一端重新请求和超限均要保留可核实的原始历史。
- 取舍。在中立策略的 run 入口内同步制定计划，按需异步缩减，避免持久写者跨模型等待。保留单批语义，不设计多层记忆。通用策略绝不拆分条目，Coding 未来仍需验证超大单轮、工具边界、实际供方计量、敏感内容、持久恢复和摘要质量。统一取消沿用 Rust 既有运行时令牌，原始数据与配置不承诺和 Python 互读。

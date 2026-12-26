# HC01 · 上下文预算与整组选取

[P03.1 提案](../../proposals/context-packing.md) · [评审](../../reviews/harness/packing.md)

上游 zhnt/loushang 的 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。只核对 docs/internals/architecture 下的设计，不读取 Python 测试或示例。相关文件按演进先后分工：

- harness/context-budget-accounting-boundary.md 把窗口百分比与固定保留量取小值、最近已观察用量及其后估算分量归到 Harness。coding/loushang-coding-compaction-policy.md 解释百分比向下取整。保留量还需考虑后续工具结果与提示增长。
- harness/context-compaction-journal-foundations.md 随后将中立分组、装配、策略和缩减协调纳入核心。组必须连续，整组最高优先级生效，任一固定则全组固定，最终仍按原始次序给出。不能隐式截断正文。Coding 可能需要分割过长轮次，不可直接将通用滚动摘要视为等价实现。
- harness/agent-transcript-maintenance-boundary.md 又把标准消息估算和检查点维护等纳入可选 Agent 配置。harness/summary-evaluation-boundary.md 分开摘要结构、证据与产品选择的检查规则。上游早期留给 Coding 的部分职责已有迁移，产品仍指定策略和质量标准。

Rust 7dede6830 的 AI 提供模型窗口，Session 持久保存原始事实，H09 保留祖先片段。实际使用需要在发送前解释预算、优先保留系统约束、避免工具请求与结果分离，在超出窗口时向用户说明原因。当前没有统一的领域无关装配协议。历史压缩与重建、有效版本上的计量、重试与溢出、摘要评估、消息授权和真实模型装配仍需后续分别验证。选取不能删除会话或工作记录，也不能把未授权内容纳入候选。

本次做不涉及正文解释的独立能力。在上游未明确处，采用非空有界标识、跳过放不下的可选组后继续、预算不合法明确拒绝、观测输入由上层核实且显式指向末条已覆盖项。沿用 Rust 模型窗口的 u64。上游对象和配置格式不承诺互读。共同设计建议明确最近优先和连续后缀的区别，避免在有巨大工具结果时误报可直接继续。

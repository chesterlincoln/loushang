# HC03 · 长会话中的工具记录如何折叠

[缩减现状](reduction.md) · [候选契约](../../proposals/review-window.md) · [会话核对](../../design/harness/03-inspection.md)

依据 zhnt/loushang 的 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。只查阅 docs/internals/architecture/harness/context-compaction-journal-foundations.md 第 284–354 行。通用协调器负责单次规划、缩减、取消与成本确认，产品决定保留、展示和持久化。Coding 有自己的超长轮次拆分和工具结果边界，不能直接采用标准滚动摘要。

Rust 54064c4df 将 Session::inspect 的可见记录与 HC02 的估算分开。记录终态、工具输出、人工批准和工作质量各有不同含义。只数 Finish.success 不能说明该轮没有失败，丢弃待执行调用会让人在重开后错判尚需核实什么。内存规划可能在不同版本、不同授权范围甚至同名会话上被误用。

本次用普通值班复核任务核实 H-05 的一部分。受信宿主先用真实会话动作构造只读窗口，把历史中已闭合、无异常的连续前缀归为一项，核对工具结果能否按原位置查回，并完整保留待核实的后缀。只验证本机短历史的只读折叠与重开，不负责模型输入压缩、工具重做、持久摘要、审批执行和 Coding 特殊策略。

D1 复现了改名污染前一轮的现象。普通四条记录成功结束，位置五合法改名，第六条开始新一轮。期望将前四条折为一项，只需三个单位，D1 却返回 Full(6)。[标题记录](../../design/harness/08-naming.md)在空闲时写入，不应改变上一轮的闭合事实。

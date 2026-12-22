# 上下文预算与用量核算

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/context-budget-accounting-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/context-budget-accounting-boundary.md)（机器辅助翻译）

## 预算决策

`loushang.harness.context.budget` 负责：

- `CompactionBudget`；
- `calculate_compaction_budget`；
- 对上下文窗口大小、百分比和预留量等输入做归一化处理。
- 比较按百分比和按预留量计算的阈值，采用更保守的一个。

计算结果由输入唯一确定。该组件不决定是否启用压缩、产品何时触发压缩或如何重建上下文。为兼容旧接口，仍可传入 `settings` 对象。组件只读取该对象的 `compact_percent` 和 `reserve_tokens` 属性，无须导入或解析 Coding 的设置类。显式传入的关键字参数优先于对象属性。

现有的 `CompactionBudget` 名称之所以保留，是因为记录描述了一个上下文压缩操作的阈值，而不是一个普通上下文绑定的总分配或内容。

## 使用量估计决策

`loushang.harness.context.usage` 拥有 `ContextUsageEstimate`，一个冻结的记录，包含：

- 估计的上下文令牌总数；
- 取自最近观察到的用法的标志；
- 估计的附属标志；
- 已知的最新使用项的索引。

Harness 只拥有记录。Coding 仍负责检查 `AgentMessage`，选择最后可信赖的助手用法，估计消息内容，并建造记录。因此，Harness 对这个迁移来说不导入 `loushang.agent` 或 `loushang.ai`。

## Coding 适配器

原 `loushang.coding.compaction.policy` 型和通用 `loushang.coding.compaction.types` 型外观被移除。产品导入预算和 `loushang.harness.context` 的用法记录和会话记录的维护记录直接来自 `loushang.harness.transcript`。

Coding 内部使用方导入焦点 Harness 负责方直接：

- 压缩阈值检查调用的 Harness 预算计算器；
- 会话上下文使用组装调用 Harness 预算计算器；
- Coding 消息估计值构建 Harness 使用率估计值记录。

`loushang.coding.compaction` 不再重现导出 Harness 记录。产品导入 Harness -- -- 从规范负责方中拥有的类别和职能；Coding 只保留其 prompt/profile 和输出质量策略。

## Coding 负责的行为

迁移不移动或重新设计：

- `CompactionSettings`，默认值，配置合并或赋能策略；
- `calculate_context_tokens`、`estimate_context_tokens` 或消息热力学；
- (a) `should_compact` 和决策触发压缩；
- 模型能力查找或上下文窗口适应；
- `ContextUsage`、`ContextUsageSnapshot`或 `CompactionDecision`；
- 过期 -- -- 之后 -- -- 压缩和分支条目解释；
- `CompactionPlan`，消息切点，会话记录重建或重试行为；
- 提示词、分支摘要、显要规则或包装策略。

上下文项引用、绑定、诊断信息和一般包装契约仍被推迟。这个迁移只建立了预算和核算职责归属，没有完成更广泛的上下文边界。

## 依赖方向

目标方向是：

```text
coding compaction and session adapters -> loushang.harness.context.budget
coding message estimator              -> loushang.harness.context.usage
```

两个 Harness 模块是独立标准库契约。它们不得导入 Coding，方法，工作，TUI，AI，Agent 运行时，提供商或产品软件包。顶级 `loushang.harness.__all__` 中不加入上下文符号。

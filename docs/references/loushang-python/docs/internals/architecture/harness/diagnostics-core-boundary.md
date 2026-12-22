# 诊断核心的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/diagnostics-core-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/diagnostics-core-boundary.md)（机器辅助翻译）

## 记录决策

`loushang.harness.diagnostics.types` 负责：

- `DiagnosticDraft`；
- `DiagnosticLevel`；
- `DiagnosticPhase`；
- `DiagnosticSource`；
- `DiagnosticRecord`；
- `ErrorReport`；
- `DiagnosticSummary`；
- `DiagnosticsQuery`；
- `StartupCheckResult`；
- `StartupCheck`。

现有的级别、阶段和来源术语原样迁移，用于描述不同产品共有的诊断位置，如启动、资源加载、运行时、加载器、会话、策略、工具、提供商、模型和 Agent。Harness 提供这些术语，各产品自行决定什么情况下生成诊断记录。

Session、条目、工具调用、来源路径和详情字段都是不透明的关联值。Harness 无须加载会话、工具、资源、提供商或模型实现，即可存储和筛选这些值。

`DiagnosticDraft` 是不可变型，无印输入型至诊断引擎。它只携带一个代码，消息，可选来源路径和不透明细节。阶段，来源，重度，时间戳和关联在引擎将草稿正常化为 `DiagnosticRecord` 时提供。

## 引擎决策

`loushang.harness.diagnostics.service` 拥有 `DiagnosticsService` 及其机制：

- 限定值的内存中记录保留；
- 稳定指纹代次；
- 重复发生汇总；
- 记录和结构化的查询过滤；
- 错误报告的最后构建情况；
- 诊断汇总；
- 一般性正常化草案和范围批次记录；
- 异常正常化和失败捕获；
- 调用方 -- -- 供应启动 -- -- 检查执行和正常化；
- 运行时记录清除。

引擎保留了现有的排序，复制标识，时间戳，容量，查询优先，汇总计数，默认启动检查代码和消息以及 JSON-safe 指纹行为。它不自行发现或注册支票。

核心引擎不导入生产方的领域模块。资源生产方使用 `loushang.harness.resources.diagnostics.resource_diagnostic` 工厂将资源标识和来源信息放置在 `DiagnosticDraft.details` 映射内。Extension，会话以及不报告一个资源的运行时生产方直接创建 `DiagnosticDraft`。

## Coding 适配器

通用 Coding 诊断外观接口被删除。Product 和扩展代码为导入记录，查询值，`loushang.harness.diagnostics` 中的规范负责方的 `DiagnosticsService` 值；Coding 仅保留 `harness.diagnostics.serialization` 和可观测性来源分类解析器作为其产品投影。Coding 的来源分类解析器仍然是 Product 负责。

Harness 诊断符号从焦点 `loushang.harness.diagnostics` 子包中公开，但不晋升为顶级 `loushang.harness.__all__` 级。Coding 内部使用方导入焦点负责方直接。

## Coding 负责的行为

迁移不移动或重新设计：

- `harness.diagnostics.serialization` 及其现有的 camelCase RPC/SDK 载荷形状；
- Coding 的可观测性来源分类法，包括其 `config` 至 `model` 策略；
- 初始化，资源，提供商，模型，扩展，会话，策略，执行或工具检查；
- 诊断排放时间或产品严重程度选择；
- 通过具体检查提供的消息补救；
- 会话诊断 filtering/projection 桥；
- CLI，打印，RPC，TUI，导出或状态行呈现；
- 持续诊断配置或产品默认值。

产品仍然负责构建检查，选择来源和阶段值，决定一个问题是否可以收回，并提出补救。

## 依赖方向

目标方向是：

```text
coding checks / sessions / tools / runtime -> loushang.harness.diagnostics.service
coding serializers                           -> loushang.harness.diagnostics.types
coding observability policy                  -> loushang.harness.diagnostics.observability_bridge
loushang.harness.diagnostics.observability_bridge -> loushang.foundation.observability
loushang.harness.resources.diagnostics     -> loushang.harness.diagnostics.types
```

诊断信息核心(`types` 和 `service`)不得使用导入 Coding，方法，工作，TUI，AI，Agent 运行时，提供商，可观测性或产品软件包。也严禁导入 `loushang.harness.resources`。`loushang.harness.diagnostics.observability_bridge` 是可选的适配器：它可以导入可观测性，但不得导入 Product。在顶层 `loushang.harness.__all__` 中不添加诊断符号；焦点诊断信息子包是规范公共负责方。

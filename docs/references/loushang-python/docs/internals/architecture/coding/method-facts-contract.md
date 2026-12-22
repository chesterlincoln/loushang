# Method 的工作事实记录契约

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/method-facts-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/coding/method-facts-contract.md)（机器辅助翻译）

## 适用范围

Method 事实是 `MethodProjector` 发出的元数据结构，因此一个准备的 Coding 轮次及其工作日志可以保留方法，计划和步骤标识，而不重新分解方法资产。

事实流程为：

```text
MethodProjector
  -> CodingDomainPreparedTurn.metadata
  -> prompt/print/mode runner parameters
  -> CodingWorkShell operation and lifecycle payloads
  -> work-log JSONL
  -> project_work_plan_runs / plans-json inspect output
```

`loushang.method` 拥有这些事实的含义和形状。`loushang.coding` 和 `loushang.harnesswork` 将它们视为不透明映射的持久性和回放。

## 稳定公共字段

`plan_facts` 有这些稳定字段：

- `plan_id`
- `method_id`
- `mode`
- `phase`
- `activity`
- `task`
- `metadata`
- `applicability`

`step_facts` 有这些稳定字段：

- `step_id`
- `title`
- `executor`
- `role_variant`
- `step_index`
- `step_count`
- `applicability`

下游代码可能依赖于这些字段名称。此处记录并覆盖到投影器测试时，允许添加新的顶级事实。删除或重命名一个稳定的字段是兼容性变更。

## 计划元数据

`plan_facts["metadata"]` 是一个稳定的允许清单，而不是 `MethodPlan.metadata` 的垃圾堆。

目前曝光的键：

- `method_kind`
- `element_type`
- `plan_mode`
- `step_count`

这些键总是出现在 `plan_facts["metadata"]` 中。缺失或不支持的来源值预测为无效。

Raw 文档头部元数据，加载器本地元数据，内部对象和实验元数据不属于 `plan_facts`。如果下游的使用方需要一个新的元数据值，则用投影器测试将其推广到这个允许清单，并更新此文档。

## JSON 安全

事实在离开 `MethodProjector` 前必须是 JSON-safe。

允许的值是：

- 字符串
- 数字
- 布尔数
- 无效
- 带有字符串键的字典
- 包含允许值的列表

类似 Tuple 的方法数据预测为 JSON 阵列。不支持的内部对象不会通过稳定的事实暴露。这保持了 JSONL 工作日志和计划 -json 检查输出序列可不下游清理。

## 适用性

`applicability` 预计为 JSON-safe 映射，其中键：

- `domains`
- `task_types`
- `contexts`
- `artifact_types`
- `modalities`
- `toolchains`
- `lifecycle`
- `capabilities`
- `complexity`
- `risk`
- `tags`

序列字段为列表。`tags` 映射字符串键到字符串列表。

## 下游职责

`CodingDomainApp.prepare_turns()` 拷贝事实从 `MethodProjection.metadata` 到 `CodingDomainPreparedTurn.metadata`。

prompt/print CLI 路径将这些映射转换为 `SubmitCodingTurn` 值。固定计划使用 `CodingWorkShell.submit_coding_plan()`，所以 `WorkRuntime` 在一个 Work 运行下按顺序执行它们的步骤；单轮次兼容性路径继续使用 `submit_coding_turn()`。

`CodingWorkShell` 持续事实：

- `SubmitCodingTurn`
- `WorkPlanStarted`
- `WorkStepStarted`
- `WorkStepCompleted`
- `WorkPlanCompleted`
- `WorkStepFailed`
- `WorkPlanFailed`

`project_work_plan_runs()` 重放 `plan_facts` 进入 `WorkPlanRun.metadata`，`step_facts` 进入 `WorkStepRun.metadata`。

下游层不应从方法资产的内部结构推断出新的语义。他们只能坚持，回放，并检查马厩事实。

## 范围之外

此契约不是 TUI 或 RPC 方法集成。

它没有：

- 启用屏幕 TUI 中的 `--method`
- 启用 RPC 模式中的 `--method`
- 添加 TUI 方法选择器或步骤状态渲染
- 变更 Agent 循环或多 Agent 调度语义
- 重写方法资产格式

TUI 和 RPC 方法集成仍由 [ARD-006: TUI Method 集成约束](ARD-006-tui-method-integration-constraints.md) 管理。

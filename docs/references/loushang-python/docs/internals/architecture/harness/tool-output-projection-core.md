# 工具输出投影

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/tool-output-projection-core.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/tool-output-projection-core.md)（机器辅助翻译）

## 职责归属堆栈

```text
loushang.foundation.json       # canonical strict JSON value algebra
  -> loushang.ai               # durable AI message schema and codec
  -> loushang.agent            # raw tool result plus boundary projectors
  -> loushang.harness          # strict journals and shared presentation runtime
  -> Product adapter           # event/RPC schemas, artifacts, UI, domain details
```

`loushang.foundation.json` 定义了核心层用于严格传输类型约束的 `JSONValue`，也负责 `JsonValueError`、校验、复制，以及按 `allow_nan=False` 设置序列化为 JSON。只接受 null、严格的内置布尔值、合法的 UTF-8 字符串、编码器支持的整数、有限浮点数、原生列表和以字符串为键的原生字典。拒绝标量或容器的子类、未配对的 Unicode 代理码位，以及虽能通过校验但运行时无法编码的值。绝不通过 `repr()` 隐式转换 `Path`、元组、集合、数据类、枚举、字节串、任意 `__dict__` 或未知对象。诊断错误路径会转义控制字符，并限制外部可控键名的文本长度。

目前，所有生产使用方都使用规范 `loushang.foundation.json`；已退役的 `loushang.protocol` 软件包不再提供第二个入口。

契约位于 AI 以下，因为 AI，Agent，Harness，Work，Channel 以及未来的产品都需要相同的传输值不变量。AI 不得导入 Agent 或 Harness，Agent 不得导入 Harness。

`loushang.foundation.observability` 拥有规范诊断信息运行时，并使用 `loushang.foundation.json.JSONValue`。诊断投影仍然是明确的规范策略，用于记录和问题细节；这不是第二个 JSON 代数。`ai.structured` 通过严格的 `foundation.json`，会话记录，事件，日志，Channel 和产品传输模式验证模式，必须同样做到。

基金会 - > AI - > Agent - > Harness - > Product 依赖方向从下负责方读到上使用方。

## Agent 职责归属

`loushang.agent.tool_output` 负责：

- `ToolOutputProjector[TDetails]`；
- `StrictJsonToolOutputProjector`，默认，已经 - JSON 的细节；
- `FunctionalToolOutputProjector`，领域记录的明示适配器；
- `ToolOutputProjectionError`，包括目标，路径和来源值类型；
- `ToolOutputPreviewPolicy`，用于限定的诊断预览。

`AgentToolResult[TDetails]` 保留了进程内工具和产品逻辑的原始领域细节，同时暴露了四个明确的视图：

| 视图 | 设计目的 |
| --- | --- |
| 会话记录 | 持久化 `ToolResultMessage.details` 与回放 |
| 事件 | 产品无关 Agent 事件序列化 |
| 钩子 | extension/observer - 安全元数据 |
| 诊断预览 | 确定性边框日志，永远不要持久化状态 |

Transcript，事件和钩子投影在第一次访问时独立地被快照。重复的序列化返回了快照的新鲜的严格 JSON 副本，所以后来对原始细节的变更和有状态投影器回调不能变更是已经观察到的传输载荷。结果包装器甚至为独立执行的投影器协议执行快照拷贝，而不仅仅是内置投影仪。

工具返回 JSON-native 细节不需要适配器。工具返回一个领域数据类或者另一个丰富的对象必须在构造时提供一个投影器。替换细节的钩子也必须提供匹配的投影器；否则，替换使用严格 JSON 默认。内容专用钩子变更保留现有的投影器。公开钩子的细节仍可区别于明确 JSON 的无效，而不通过公共 `details` 领域暴露一个哨兵；抄袭和腌制保持这种区别。钩子 `is_error` 和 `terminate` 的覆盖只接受精确的内置布尔或无效。一个编组的钩子处理流程每次细节或投影器变更时都会重算 `hook_details`，所以后来的观察者从没有收到新生的结果配对的过期安全视图。

## 投影时间和失败

工具发送部分更新时，必须在更新回调内部同步取得事件投影快照并完成校验，然后才能将控制权交还工具。更新无效时将其丢弃并记录 `tool_output_update_projection_failed`，不对外发送原始详情。

内容快照既验证严格 JSON 表示法，又验证已知的 `TextPart`/`ImagePart` 字段模式。一个数据类的实例具有无效的运行时字段类型，即使其编码值属于 JSON 代数，也是投影失败。终端 `is_error` 和 `terminate` 值在事件或消息排放前还需要精确的内置布尔；不评估任意的真相。一个结构化的回退将一个无效的 `terminate` 值强制为假，`is_error` 为真，因此回退本身仍然可以编码。

最终结果在钩子运行前验证任何需要的钩子视图，然后在终态事件或会话记录消息发布前验证会话记录和事件视图。终端释放边界执行此不变量执行工具和即时 preparation/validation 失败。失败变为错误工具结果，其稳定码 `tool_output_projection_failed` 和 JSON 细节包含 `target`，`path` 和 `valueType`。原始的不可预测值不复制为日志，事件载荷，钩子载荷或诊断记录。

投影器异常也是无人信任的边界。其目标路径和值型元数据在进入错误工具结果或诊断记录前经过验证和定界。后工具钩子失败保留了工具现有的 `terminate` 决定，因此可观察性或扩展失败不能静默恢复一个结束工具的运行。

投影回调应产生确定性结果，不带副作用。首次访问时生成快照，避免下游多个编码器对同一视图重复调用投影回调。

## AI、Harness、与 Product 接入

`ToolResultMessage.details` 是 `JSONValue`，AI 消息编解码器在不进行兼容性强制的情况下验证。现有的 JSON 会话记录仍可读；只写新非 JSON 细节的尝试现在失败。消息也坚持了选入 `terminate` 比特的活性，回放呈现保留了相同的终态。

Coding 的会话记录读取器为前写入方制作的会话文件提供了狭义的旧版异常：非无限数字符号作为字符串拼写保存，未发售的代词码单元作为逃出文本保存，每个受影响的行发出一个 `legacy_session_json_migrated` 日志诊断。来源文件没有隐含地重写。Harness 日志解析和每个新附件仍为严格 JSON。只有语法的 `parse_legacy_jsonl_line()` 辅助函数是明确的，并选入；它在不指定迁移语义的情况下返回遗留常数，而 Coding 则拥有值转换，并通过规范 Foundation 契约使用严格的 Foundation JSON 倾销器来写入迁移的临时行。

Harness 日志编解码器在打开持久化写前验证每个编码的映射，在读取时拒绝非标准常数和无效的严格值，并总是与 `allow_nan=False` 一起倾销。Harness 呈现在调用渲染器前通过它的会话记录视图投放一个实时结果，并将渲染器从结果的内容列表中隔离出来。这使得实时渲染和回放渲染消耗相同的结果语义。

明晰的 `loushang.harnesswork.integrations.agent_session` 桥与 AI 编解码器的 Agent 消息序列化，接受自定义 Agent 消息的注入产品消息序列器，并与 Agent 事件视图的工具 update/end 结果序列化。它严格地说快照每载荷在建造 `WorkEvent` 之前。内存中和 JSONL 事件日志执行同样严格的快照契约。Channel 消息封装编码验证了完整的传输对象，而解码则使用精确的模式类型而非 `str()` 或 `int()` 强制。这些边界中没有一个保留 `asdict()`，Tuple，日期时间，`__dict__` 或 `repr()` 回落。该桥是文件记载的依赖异常，从 Work 包根目录中懒散地暴露出来；导入 Work 或 Channel 协议类型不会装入 Agent 或 AI。无关的 Work 运行时模块仍为 Agent 中的独立。

Coding 仍对其会话和传输模式负责：

- 会话条目编解码器只接受严格 JSON 元数据；
- `BranchSummaryDetails` 在进入会话存储前具有明显的 `readFiles`/`modifiedFiles` 投影；
- 上下文使用量和 HTML 会话统计数据明确显示已知数据类别；
- Coding 事件序列化消耗 Agent 事件视图；
- Coding 错误诊断信息消耗了预测的事件细节，而不是原始的工具细节；
- Coding RPC 有文献记载的传输适配器用于数据类，`Path`，映射，列表以及 Tuples，但拒绝循环，集，任意对象，非弦键，非无限浮标，`__dict__` 发现和 `repr()` 回退。RPC 输入解析拒绝命令分发之前的非标准 JSON 常数，Princess JSON 事件接收端执行相同的严格的输出代数。

Product 适配器仍然拥有工具具体细节词汇，交付物意义，事件字段名称，RPC 兼容性，terminal/web 渲染以及决策，其中投影适合一个产品钩子。

## 范围之外

此核心不为：

- 将产品事件或会话记录模式移动到 Harness 中；
- 使 Harness 直接依赖于 AI；
- 序列化凭据或认证状态；
- 从任意 Python 对象推断领域语义；
- 将日志预览作为可回收的持久化表示；
- 要求每个投影目标曝光相同的元数据。

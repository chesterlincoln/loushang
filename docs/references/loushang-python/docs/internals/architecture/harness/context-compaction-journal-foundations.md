# 上下文、压缩与日志基础机制

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/context-compaction-journal-foundations.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/context-compaction-journal-foundations.md)（机器辅助翻译）

## 决策摘要

Harness 将拥有两个相关但截然不同的基础：

1. `loushang.harness.context` 拥有不透明上下文项，分组，包装，压缩契约，标准 planners/strategies，协调和压缩诊断信息。
2. `loushang.harness.journal` 拥有仅通用的附加记录存储，编解码器协议，JSONL 分帧，文件加锁以及父级链接的分支关系图。

上下文压缩和日志的维护必须保持不同的操作：

- 上下文压缩变更绑定的投影发送到模型，绝不删除来源日志记录；
- 一个成功的上下文压缩返回一个交付物到 Product，它决定是否和如何附加领域记录，如 Coding 的 `CompactionEntry`；
- 可重建的投影指数由后续的 Runtime 数据基础波提供；日志抵消检查点，破坏性日志真空，保留仍被推迟。

产品选择压缩扳机，策略，归约器，持久化策略和领域投影。Harness 提供了可用的默认机制和战略，而不仅仅是协议。

## 中立上下文模型

### 上下文项目

Harness 上下文物品在不理解其领域载荷的情况下，为确定性包装携带足够的结构：

```python
T = TypeVar("T")

@dataclass(frozen=True)
class ContextItem(Generic[T]):
    item_id: str
    kind: str
    content: T
    estimated_tokens: int
    group_id: str | None = None
    priority: int = 0
    pinned: bool = False
    metadata: Mapping[str, object] = field(default_factory=dict)

@dataclass(frozen=True)
class ContextBundle(Generic[T]):
    items: tuple[ContextItem[T], ...]
    source_tokens: int
    metadata: Mapping[str, object] = field(default_factory=dict)
```

`kind`，`group_id` 和元数据的值为不透明到 Harness。Coding 适配器可以使用一个组来表示 user/assistant 轮次或一个工具 call/result 对。研究适配器可以将声明与它的证据 refs 组合在一起。PPT 适配器可以用交付物状态它引用组合一个幻灯片修订版本。

Harness 只验证结构不变量：

- ID 是非空的，在一个绑定内是独一无二的；
- 令牌估计数与非负数整数正常化；
- 一组中的物项是毗连的，在解剖学上是选定的或移除的；
- 组优先是其项目的最大优先级，任何被钉住的项目都会将整个组钉住；
- 优先级或后置性控制选择，但最后包装的绑定总是按原来源顺序排放；
- 被绑定的团体从未被悄悄地清除。

非毗连的重复组 IDs 生成一个诊断。第一个 Harness 策略不分裂一个组。需要拆分组的产品在相同的压缩契约上执行自定义规划器；Harness 不应该在本波中引入一种投机性的通用分裂——策略语言。

Harness 不检查内容，也不决定哪些产品事实值得打针。后续结构突出分数器只对中性项目字段和元数据适用 Product 提供重量；产品仍然拥有内容信号和选择策略。

### 上下文打包

`ContextPacker` 在目标令牌预算下拥有确定性选择。其输入为 `PackingRequest`；其输出记录选定和省略了编号、记账代号、溢额和诊断信息。

第一个实现规定：

- 稳定的插入顺序包装；
- 具有稳定联系的优先第一包装；
- 原子分组包装；
- 强制固定物品处理；
- 单靠内容超过预算时，明显溢出；
- 不透明载荷没有隐含的截断。

载荷的切变仅由注射的归约器或知道载荷模型的产品适配器进行。

## 压缩模型

### 契约

压缩分离为规划，还原，包装。触发策略在第一波中仍然是 Product 决策；现有的 Harness 预算和用法记录提供了中性输入：

```python
class CompactionStrategy(Protocol, Generic[T]):
    def plan(self, request: CompactionRequest[T]) -> CompactionPlan: ...

class ContextReducer(Protocol, Generic[T]):
    async def reduce(
        self,
        request: ReductionRequest[T],
    ) -> ContextItem[T]: ...
```

实现期间可以对确切的公用名称进行调整，但需要区分顾虑。Harness 绝不能用调用和 AI 模型本身。产品提供 `ContextReducer`，可能使用 AI 模型，确定性归约器或远程服务。

`CompactionRequest` 搭载了目标预算，即简易制作战略所需的 `summary_reserve_tokens`，前一个摘要作为不透明上下文项，产品指令，溢出行为，中性取消信号传递给归约器，没有改变。`ReductionRequest` 包括选定的项目批次和 `max_output_tokens`。返回的概要项目报告了其实际估计值。

在减少协调器重新包装摘要和保留分组后。如果结果仍然超过目标，则配置的行为是明确的：`report_overflow` 或 `raise`。协调器从未默不作声地放下钉子或新总结的内容来让断言通过。

### 标准策略

第一波提供两种可用标准战略加上打包机的选择模式优先级：

1. `RecentWindowStrategy` 保留了在钉住内容后适合的最新完整组。它不进行总结。
2. `RollingSummaryStrategy` 标记一个批次旧的完整组，用于注入归约器，保留已配置的预算汇总，并保留返回的汇总加上最近组。报告可列入前一个摘要项目。

产品不引用压缩选择退出。优先包装是 `ContextPacker` 的排序模式，而不是第二个策略类。

Coding 的现有规划器不等于标准 RollingSummary。它可以将一个超大小的轮次，分别总结历史和一个轮次前缀，避免工具结果切点，并从 `first_kept_entry_id` 重建。Coding 因此在第一波中保留了 `CodingCompactionStrategy` 和归约器适配器，同时将协调器状态和中性包装契约交给 Harness。标准 RollingSummary 由产品无关固定装置验证；Coding 在显示平等之前不得采用。

`HierarchicalSummaryStrategy` 被明确推迟。只有在单批次滚动摘要产生证据之后，才应添加该摘要。第一波决不能建立投机性的多层次记忆系统。

### 协调器

Harness 协调器拥有：

- 单活性压缩强制执行；
- 调用方提供理性字符串；
- 取消和状态快照；
- 规划器和归约器调用顺序；
- 诊断捕获；
- 可配置的失败行为：`keep_original` 或 `raise`；
- 核实结果是否满足目标预算或报告明显的溢出。

取消必须被协调器和归约器同时观测到。在还原前，它会返回一个与原绑定在一起的已中止的结果。归约器 IO 期间，中性信号被转发，任务取消被传播。Harness 从未坚持过已中止或失败的结果。因为持久化是 Product 负责，所以协调器内部没有模棱两可的"压缩成功但检查点失败"的事务。

它不拥有模型选择，重试分类，提示词，成本策略或产品 UI 状态文本。

### 压缩记录

由 Harness 负责的记录应概括当前 Coding 记录中可重复使用的部分：

- `CompactionRequest`，包括简易储备、行为溢出和取消信号；
- `CompactionPlan` 带有保留、摘要和省略 item/group 标识；
- `CompactionResult` 包含输出绑定，令牌核算，诊断信息，溢出和 abort/error 状态；
- `CompactionStatus`；
- `ReductionRequest` 和一个可选的 `CompactionArtifact` 返回 Product 为领域投影；
- 压缩原因作为打开字符串或元数据而非 Coding 特有的 enums。

Coding 兼容性别名只有在构造器字段和行为可以保持相同时，才能保留现有的 `CompactionStatus` 和 `CompactionPlan` 的部分。当 Coding 的记录嵌入 `AgentMessage` 或会话记录特定字段时，不要强制使用虚假的标识别名；使用细投影适配器。

## 日志模型

### 通用快照

JSONL 引擎型通用于产品头和记录。它不将每个 `SessionEntry` 或 `EventLogEntry` 包裹在第二个持久化消息封装中：

```python
H = TypeVar("H")
R = TypeVar("R")

@dataclass(frozen=True)
class JsonlSnapshot(Generic[H, R]):
    header: H | None
    records: tuple[R, ...]
    diagnostics: tuple[JournalDiagnostic, ...] = ()
```

JSONL 引擎必须同时支持头号日志和无头号记录日志。Coding 会话文件保持他们的第一行会话头。现有的 Work 事件日志文件仍然无标题。最初的采用不得只为了匹配新的 Harness 消息封装而改写现有的文件。

### 编解码器边界

这个通用日志软件包拥有 JSON 分帧和焦化编解码器协议，而不是具体载荷模式。无头日志不能执行假头方法，所以头和记录编解码器保持分离：

```python
class JournalRecordCodec(Protocol, Generic[R]):
    def encode_record(self, record: R) -> Mapping[str, object]: ...
    def decode_record(self, value: Mapping[str, object]) -> R: ...

class JournalHeaderCodec(Protocol, Generic[H]):
    def encode_header(self, header: H) -> Mapping[str, object]: ...
    def decode_header(self, value: Mapping[str, object]) -> H: ...
```

JSONL 引擎收到一个可选的 `JournalHeaderCodec`；`None` 表示日志为无头。Harness JSON-value 正常化器支持 JSON scalars，映射和序列。它决不能默默地将带有持久化格式的 `repr()` 的任意对象序列化。不支持的值生成调用方所选择的有类型的错误或诊断。

[Agent Transcript 配置](agent-transcript-profile-boundary.md) 由 AI 基编解码器和 Agent 扩展注册表组成，用于共享记录。产品拥有领域——特制载荷和投影。HarnessWork 拥有 `WorkOperation`，`WorkEvent` 和 `EventLogEntry` 的编码。通用日志仍为消息和载荷语义的独立。

Harness 可能会在别处导入稳定 `loushang.agent` 值原始人，但这个日志设计仍然是不透明，而不是导入 `loushang.ai`。

### JSONL 引擎

共享的 JSONL 引擎拥有：

- 横平台 shared/exclusive 锁机制；
- 父级目录创建；
- 可配置的 flush/fsync 附件；
- 原子通过同一目录临时文件重写并替换；
- 可选标题 encode/decode；
- 记录 encode/decode；
- 行号码和来源路径诊断信息；
- 可配置无效记录行为；
- 中断后部分跟踪行的可选容忍度；
- 通过编解码器保存原始的文件格式和字段拼写。

编码、加载和耐久性是配置，因为当前的使用方没有相同的行为。一个聚焦的 `JournalFormatProfile` 控制 UTF-8 编码，新线，`ensure_ascii`，`sort_keys` 以及分离器。`JournalDurabilityProfile` 控制附属文件加锁，锁模式，冲和 fsync。`JournalLoadPolicy` 控制头存在，头部无效，中间记录无效，部分后端为行。Coding 选择其当前需要的标题+ 锁 + fsync + 默认 `json.dumps` 配置。Work 选择其当前无标题 + no- 锁 + no- fsync + `ensure_ascii=False, sort_keys=True` 配置。Harness 可以提供命名的预设，但产品适配器做出选择。

标准载荷策略为 `strict` 和 `skip_invalid_records`。Coding 采用保存其当前行为的策略：无效或缺失的页眉为 fatal/recoverable 由 Coding 外观接口表示，而无效的条目行则跳过。Work 保留了它公认的严格的行为。Work 的兼容性编解码器可以在调用严格的 Harness JSON 写入方之前，使其不支持的载荷对象与其当前的 `repr()` 回退正常化；Harness 本身没有添加回退。

引擎不得执行产品保留，文件命名，会话目录，用户可见的恢复消息或加密策略。

### 后续索引与延迟投影检查点

Coding 的会话指数仍然是 Coding summary/query 投影，但后续的 Runtime 数据基础波将其版本的 JSON 持久化，过期检测，腐败保存，重建的回调移动到 `JsonProjectionIndex`。Coding 仍然拥有投影模式，目录扫描，新鲜度谓词，查询排名以及索引位置。递增的日志抵消检查点和一个 `CheckpointStore` 仍然被推迟。

Product 可以像 Coding 对 `CompactionEntry` 一样，将一个领域压缩交付物附加到它的来源日志上。这记录仍然是来源历史，而不是 Harness 恢复缓存历史。未来的 `ProjectionCheckpoint` 可以在覆盖的记录位置上进行缓存的不透明投影，但必须能够独立重建，并且不能与上下文协调器结合。

## 分支与分叉机制

`BranchGraph` 在记录 ids 和父级 ids 上运行。它负责：

- 唯一编号校验；
- 确定性子项指数；
- 根目录和叶片计数；
- 路径对根目录和祖先查询；
- 最低共同祖先；
- 路径选择由任何现有节点进行；
- 拖动父级，自我父级，重复- id，循环诊断信息；
- 叉计划，从选定的节点复制可见的祖先路径。

关系图腐败处理是明确的。严格的构造模式拒绝重复的 ID，dangling/self 父级和循环。兼容的模式释出诊断信息，使用最后记录 - wins 查找作为重复的 ID，将树投影的拖曳或自父级作为根目录处理，并在父级行走时第一次重审的 ID 时切割一个周期。根目录和子项输出保留了来源的插入顺序。Coding 在获得周期终止时选择兼容的模式来保留被接受的行为。Harness 决不能在不规范的输入上输入无约束的父级行走。

关系图不理解消息，声明，幻灯片，交付物，模型或工作步骤。产品决定：

- 在产品上下文中可见哪些记录种；
- 叉复制记录或引用复制不可变来源日志；
- 目标日志头和元数据；
- 选择分支后重建的产品状态；
- 分支命名，保留，审批和 UI。

Coding 的 `SessionManager` 仍然为公众产品外观接口。它代表关系图架构，分支路径，树质地形以及叉记录选择到 Harness，同时保留 SessionHeader，SessionEntry，标签事件，上下文重建，cwd，model/thinking 状态，文件命名以及会话摘要。

## 工作日志接入

`loushang.harnesswork` 仍然是操作，事件，run/plan/step 投影，交付物 refs，交付提示和 Work 事件模式的负责方。它可能依赖于下 Harness 日志引擎；Harness 绝不能是导入 Work。

Work 采用应：

- 保护 `EventLogBackend`、`InMemoryEventLogBackend` 和 `JsonlEventLogBackend` 公共导入；
- 路由只匹配 JSONL encode/load/append 机制到 Harness；
- 保留现有的字段名称、顺序、查询过滤器、位置和文件格式；
- 离开 Work 正常化，内存中后端位置，过滤，查询，回放，订阅和投影语义在 Work 中。

第一波故意不将通用查询或订阅 APIs 添加到 Harness 中。仅移动 JSONL 机制就是所支持的作用域，预计不会有 Work 类成为 Harness 标识的别名。

## Product 职责归属矩阵

| 关切 | Harness | Product / 子系统 |
| --- | --- | --- |
| 上下文项目标识和分组 | 记录与不变量 | 映射领域 facts/messages 改为项目 |
| 令牌预算 | 正常化和核算 | 模型能力查找与默认值 |
| 上下文打包 | 群感确定性引擎和可解释的结构显著性 | 内容重量，选择，优先级和固定值决策 |
| 压缩触发条件 | 现有预算/使用输入记录 | 启用、触发和重试策略 |
| 压缩规划 | 标准 recent/single 批次滚动战略 | 策略选择和 compatibility/custom 规划器 |
| 简数减少 | 异步归约器协议，协调，配置装配和结构校验 | 准确的提示词文本，模型，温度，内容规则 |
| 压缩持久化 | 无暗写 | 领域交付物投影和日志附录 |
| JSONL | 加锁、分帧、append/load/recovery | 模式，命名、位置、保留 |
| 分支关系图 | 地形学、祖籍、叉选择 | 状态重建与对产品可见语义 |
| 索引/检查点 | 可重建的 JSON 投影索引机制 | 投影模式/查询/缓存策略; 日志抵销的检查点推迟 |
| 诊断信息 | 结构代码和来源信息 | 补救和与用户联系的分组 |

产品特有策略的例子仍在 Harness 之外：

- Coding 保留了工具 call/result 对，文件变更，当前模型思维水平，及其准确的总结提示词；
- 研究保留声明、引文、证据、来源可靠性和报告修订版本状态；
- PPT 保留当前 deck/artifact 投影和幻灯片依赖；
- 合作保存未解决的决策、指定任务和协作状态；
- Work 保留审计事件，即使一个受约束的模型上下文使用紧凑的投影。

## OEM 与 Extension 集成

压缩是产品组装时间的替换型能力。Harness 接受一个注入的策略和归约器。产品或 OEM 可以选择标准 Harness 策略或提供自定义实现。

除非 Extension Runtime 有具体替换槽位处理路径和策略关卡，否则不要在此波中添加一个 `compaction` 扩展接口。直接协议注入就足够初始迁移了。Extension 包装可以在以后添加，而不改变压缩契约。

日志编解码器和存储位置也是产品组装依赖，不是动态可替换的扩展钩子被默认取代。在打开日志之前必须选择存储替换。

## 兼容性要求

### Coding 文件兼容性

初始迁移必须保留：

- Coding 会话 JSONL 第一行头；
- 所有现有的 camelCase 字段名称和可选字段省略行为；
- 错误和恢复代码无效；
- 无效条目行跳过行为；
- 附加 fsync 和原子重写行为；
- 会话 id，cwd，父会话，叶选择，标签和叉输出；
- 公众 `loushang.coding.SessionManager` 导入；退役的 `coding.store` 软件包没有保存；
- 当前压缩触发，切点，保留消息，摘要载荷，当 Coding 选择其兼容性策略时公开结果行为。

现有的文件必须在没有迁移的情况下打开。通过适配器生产的新文件必须保持前迁移 Coding 编解码器对当前格式版本的可读性。

### Work 文件兼容性

初始迁移必须保留：

- Work EventLog JSON 字段名称和 ISO 印记；
- append/query/subscribe 排序和位置行为；
- run/session 过滤器和限制；
- 现有的内存中和 JSONL 公共架构；
- 添加器未知的载荷字段。

### API 兼容性

接受 Coding 和 Work 公共路径仍可通过轻量适配器或别名提供。内部使用方应直接导入 Harness 负责方只针对真实的由 Harness 负责的记录和机制。兼容性不能保留第二个实现。

## 依赖方向

目标方向是：

```text
Coding compaction/session/store adapters -----> loushang.harness.context
                                         \----> loushang.harness.journal

loushang.harnesswork event-log adapter --------------> loushang.harness.journal

future product adapters ----------------------> both Harness packages
```

禁止方向：

```text
loushang.harness.context -> coding / work / method / TUI / AI / products
loushang.harness.journal -> coding / work / method / TUI / AI / products
loushang.harness         -> product codecs or product storage policy
```

Harness 上下文和日志软件包可能依赖于 Python 标准库类型和现有的 Harness 诊断信息。上下文可能使用已有的 Harness 预算记录。日志软件包不能依赖上下文；压缩交付物是由 Product 负责的值，因此两个机制仍然独立地重复使用。

## 范围之外

这波不：

- 将产品总和提示词或模型调用移动到 Harness；
- 定义一个通用的会话记录载荷模式；
- 移动 WorkEvent、MethodPlan、ArtifactRef 或产品领域记录；
- (a) 含蓄地坚持或删除模型上下文；
- 采用日志抵消的投影检查点存储；
- 在理解另一个触发形状之前定义一个通用压缩触发协议；
- 执行破坏性日志真空、保留、加密、远程存储、复制或数据库；
- 执行分级内存，向量搜索，长期用户配置或内存产品；
- 移动 Coding UI，命令，导出格式，会话命名或查询相关性；
- 移动 Agent/AI 消息序列化而未加接受的 AI-layer 负责方；
- 添加无工作注入路径的扩展接口类型。

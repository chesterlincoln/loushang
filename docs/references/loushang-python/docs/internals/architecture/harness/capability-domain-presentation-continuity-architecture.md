# 能力、领域、呈现与会话延续

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/capability-domain-presentation-continuity-architecture.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/capability-domain-presentation-continuity-architecture.md)（机器辅助翻译）

## 问题

第一个 `/resume` 实现在名义上共享的选择器中暴露了 Coding 的假设：

- `current`、`repository` 和 `all` 作用域假设为文件系统和 Git；
- `Ctrl+W worktrees` 和 branch/worktree 标签假定为 Coding；
- 在第一个帧之前，所有行都急切地实现；
- 选择器接收现成的字符串，所以另一个通道无法重用字段的含义；
- 激活假设每个选中的项目都可以在已经活动的 Coding 运行时内还原。

把这些假设移入 Harness 会使得 PPT，设计，Research 和产品组成一个混合 OEM 配置假装为 Coding。将整个选择器移动到 Coding 中，每产品个会重复搜索，页码，焦点，预览和激活机制。

因此，设计需要回答一个更广泛的问题：

> 一个宿主如何组成数个领域能力，暴露他们通过
> 不同的通道，并保留独立或统一连续性不包含
> 教授 Harness 任何产品的交付物或工作区语义吗？

## 四个独立维度

" 能力 " 一词不得带有四个无关的含义。架构型机车使用四个显式轴。

### 领域

一个领域拥有词汇，交付物语义和领域策略。

示例：

- Coding 拥有寄存器，分支，工作树，代码变更以及 Coding 完成标准。
- 呈现拥有甲板，幻灯片，扬声器笔记以及滑动代次策略。
- 设计拥有画布，资产，层和设计合作语义。

领域不是插件槽位，也不一定是可单独发出的应用。

### Runtime 能力

运行时能力选择是通过现有的 `RuntimeCapabilitySlot`，`RuntimeProfileLayer`，准入，解析和绑定机械选择的可堆肥的实现。

例子包括一个资源运行时，提示词第输入编辑器节，技能激活策略，tool/command - 包装配机制，审批解析器和连续性提供商包工厂。具体产品工具、命令和提示词包仍然是其绑定装配机制所消耗的缴款数据。连续性提供商包选择不同：它是一种被获准的运行时实现，其约束值为 `ContinuityProviderPack`。V1 不为连续性提供方添加第二个实时的 contribution/composer 路径。能力可以被多个域共享。安装一个能力并不意味着它拥有一个会话。

此设计不添加另一个能力注册表。

### 交互体验

体验是由 Product 或 OEM 选择的用户化装配根。它选择域，运行时配置，导航，品牌，命令和通道。

示例：

- Coding CLI：在终端体验中一个 Coding 领域。
- 幻灯片编辑器：图形体验中的一个呈现领域。
- OEM 工作室：一个 Shell 中的 Coding，呈现和设计域。

经验是策略应用的地方。Harness 可以描述和编译它，但不能决定一个 OEM 暴露的哪个域。

### 连续性单位

连续性单元是最小的持久化聚合，可以单独列出，预览，并启动。

示例：

- (一) Coding Agent 会话；
- 与甲板有关的一个呈现代次会话；
- 设计协作会话；
- 一个 OEM Studio 项目，有意恢复 Coding，呈现和设计状态一起运行。

能力，领域，经历和连续性单元都是故意多对多的：

```text
domain ──uses──> runtime capabilities
experience ──selects──> domains + capabilities + channels
continuity unit ──belongs to──> one activation owner
continuity unit ──may reference──> several domain artifacts
```

多能力 OEM 必须明确选择其连续性语义：

- **独立**：Coding、PPT 和设计各缴纳其应偿还单位；
- **统一**：OEM 提供一个工作室连续性提供商，以恢复汇总；
- **hybrid**：两者都出现，分别具有明显的提供商和目标标识。

Harness 决不能从安装的能力中推断出这个选择。

Product 适配器和 OEM 是 ownership/source 的概念，而不是附加轴。Product 适配器拥有领域语义和策略。OEM 允许的用品可覆盖或定义新的 Product 适配器。经验是用一个 Product 计划加通道和呈现绑定制成的不可变用户显示装配；这不是另一个可执行文件注册表。

因此，混合 OEM 可以采取两种不同的形式：

- 一个 `oem-studio` Product 计划将 Coding、呈现和设计领域模块组成一个经验；
- 宿主显示若干单独的 Product 计划和开关在它们的经验之间。

第二种形式不能使用 `RuntimeProfileBinder.rebind()` 来跨越一个 `product_id` 边界。需要由宿主负责的目录和生命周期来单独接收 Product 绑定。

## 常规装配规则

连续性是可选的。相同的四轴模型适用于每架能力：

| 问题 | 负责方/模型 |
| --- | --- |
| 这是可重复使用的机制还是实现选择？| Harness 运行时能力槽位/机制 |
| 它是否定义了交付物词汇，策略或完成语义？| Product 领域适配器 |
| 哪个领域，通道，品牌和默认值船一起？| Product/OEM 经验装配 |
| 它的持久化状态能否独立发现并激活？| 连续性 Provider |

例如，一个图像——代次工具包可以服务于呈现和设计而不成为领域，页面或可回收的单位。Coding Git/worktree 策略即使它的文件系统机制是共享的，仍留在 Coding 领域中。安装摘要不会自动添加摘要列或另一个会话类型。

通用 Product/OEM 初始化仍：

```text
Product/OEM selects Domain modules and policy
  -> Domain modules supply Product-owned content and approved pack inputs
  -> ProductRuntimePlan declares selectable mechanism slots
  -> OEM/extension layers pass Product admission
  -> RuntimeProfileResolver + RuntimeProfileBinder bind mechanisms
  -> Product/OEM Host assembles the Experience and channels
```

命令，提示词，技能，工具，资源，审批和配置继续使用其现有的 Harness 机制和 Product——拥有的语义。下文定义的连续性提供商包在同一流程中只是另外一个可选的槽位。

## 职责归属与依赖方向

```text
OEM / Product composition root
  ├── product domains (coding / presentation / design / ...)
  ├── channels, branding, and Product UI bindings
  ├── continuity providers and activation policy
  └── ProductRuntimePlan + admitted contribution layers
                    │
                    v
  harnesstui / web / SDK channel adapters
                    │
                    v
  harness continuity mechanisms
                    │
          ┌─────────┴──────────┐
          v                    v
  provider summary index   runtime/session transition mechanisms
          │                    │
          v                    v
  domain authoritative store   active Product runtime
```

依赖规则是：

- Harness 不使用导入 Coding，呈现，设计，Git 具体 TUI 或具体存储。
- `harnesstui` 导入中性 Harness list/continuity 记录和终端原语。它不发现会话或解释产品字段。
- Product 连续性适配器项目领域数据进入固定公用 summary/preview 契约。Product 特有历史 UI 如果以后需要，则是一个单独的接口，而不是一个插件到普通的恢复页。
- Product/OEM 连续性提供方可能拥有权威发现，查询翻译，编辑预览，目标校验和候选项准备。5B 阶段为后来被允许的 Plugin Provider 冻结了较窄的便携式导入契约，但不注册或执行。
- Product/OEM 宿主号机车完全拥有激活策略，序列化，提交，运行时型转向架，通道型机车重新绑定。
- OEM/Product 装配根是唯一一个组装提供方，策略和通道的地方。

## 复用现有能力运行时

现有的配置运行时仍然是可执行文件能力选择的权威。此设计添加了它可以选择的声明；它不绕过准入，也不引入可变的全球服务定位器。

第一个新标准槽位应为：

| 槽位 | 结构 | 适用范围 | 刷新 | 目录 |
| --- | --- | --- | --- | --- |
| `continuity.provider_packs` | 排序 | 进程 | 密封 | 提供商 -- -- 软件包执行 |

`process` 是预定的生命周期，而不是由 `RuntimeProfileBinder` 自动提供的全球单例。Product 装配根为它的 Product 计划创建了一个进程级 `RuntimeProfileBinding`，每个 `ExperienceComposition` 消耗已经绑定的，不可变包值。它不会引发另一个束缚。未来宿主拥有数个 Product 计划，每被接纳 Product 计划可能拥有一个这样的进程级绑定。`sealed` 防止选定软件包在位置上重新组合；处置仍归绑定生命周期所有。

OEM 可以宣布额外的产品拥有的槽，用于体验导航或频道适配器，但这些槽在两个独立产品需要相同的生命周期之前不应成为标准。

唯一的提供商建造路径是：

```text
continuity.provider_packs slot
  -> profile admission and resolution
  -> RuntimeProfileBinder
  -> provenance-bearing ContinuityProviderPack values
  -> flatten packs and reject duplicate provider IDs
  -> ContinuityHub
```

每个绑定包都可能暴露一个或一个以上的提供方。这一点很重要，因为当前有序的槽位解析器调试了相同的 implementation/version；不得将多个提供方作为配置的重复选择加以走私。一个经验装配只消耗绑定的包结果，无法命名或解决另一个提供商工厂。

Runtime 配置槽位继续录用 Product - 和 OEM-sourced 提供商包。[阶段5B 基金会](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-provider-phase5b-contract.md) 型机车增加了可移植只读契约型机车和一台 Product 型机车——拥有的激活型机车。[阶段 5C 生命周期](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-provider-phase5c-contract.md) 单独组成负责方接收安装的 Plugin 提供方通过该桥而无需给予插件或扩展的配置槽位本身。任意 Extension 层和 Plugin 变更仍然不支持。

连续性摘要和预览声明是固定的 JSON-safe 数据契约，而不是可执行文件决定权。V1 没有自定义列表列，过滤器，也没有渲染器贡献接口。这故意避免发明渲染器准入和回退策略，只是为了执行恢复。

已解决的运行时快照存储提供商实现 IDs，版本和 JSON 配置。它从来不是存储工厂，凭据，实时的目录或 channel/UI 对象。因此，一个恢复的单元可以在创建可执行文件对象之前验证兼容性。

## 装配契约

Product 或 OEM 在初始化期间创造了一个不可变体验装配。以下结构仅用于说明：

```python
@dataclass(frozen=True)
class ExperienceDescriptor:
    experience_id: str
    label: str
    domain_ids: tuple[str, ...]
    default_domain_id: str | None


@dataclass(frozen=True)
class ExperienceComposition:
    experience: ExperienceDescriptor
    capability_profile: ResolvedRuntimeProfile
    continuity_providers: tuple[BoundContinuityProvider, ...]
```

这些是设计形状，而不是这些确切的类名的授权。重要财产有：

- 准入和解析之后的不可变；
- 仅由现有运行时绑定器解决的提供商包；
- 每一绑定的提供商保留其已解决的选择来源信息；
- 提供商描述符使用稳定的 IDs 而非导入的 Product 型；
- 确定性优先和来源信息优先；
- 会话启动后无任意的运行时注册。

OEM Studio 装配可能选择3个独立提供方+一个总提供商：

```text
oem-studio
  ├── coding.conversation
  ├── presentation.deck-session
  ├── design.canvas-session
  └── oem-studio.project          # optional unified continuity unit
```

UI 可以显示全部四个，也可以应用 OEM 策略来隐藏冗余的视图。

1 – 3 阶段定义一个 `ExperienceComposition`，并且只将其接纳的提供方。交叉经验发现并非隐含。阶段 4 可增加一个由宿主负责的 `ExperienceCatalog`，其中载有经认可、懒散可操作的经验说明和工厂。在此之前，设计并不具有声明跨经验联合会。

## 连续性契约

### 不透明目标

共享层路由 a 选定项目而不解释其标识：

```python
@dataclass(frozen=True)
class ContinuityTarget:
    provider_id: str
    opaque_id: str
    revision: str | None = None
```

`opaque_id` 可以是会话 ID 型，数据库键型，甲板会话 ID 型，也可以是 OEM 总和 ID。它不被认为是路径。`revision` 支持在上市和激活之间乐观的校验。`provider_id + opaque_id` 为权威路由；复制目标中的领域 ID 将允许它与提供商描述符冲突。

### 查询

```python
@dataclass(frozen=True)
class ContinuityQuery:
    text: str = ""
    provider_ids: tuple[str, ...] = ()
    domain_ids: tuple[str, ...] = ()
    sort_id: Literal["updated", "created"] = "updated"
    descending: bool = True
    page_size: int = 25
    cursor: str | None = None
```

没有标准 `repository`，`worktree`，`deck` 或 `team` 字段。V1 在普通页面中刻意没有 Product 特有过滤器。提供方将常见的文本搜索转换为他们的私有索引语义。需要分支，工作树，甲板负责方的 Product 或帆布团队过滤，可以在其领域目录上单独提供 Product 历史接口。

Hub 验证了这个外部的查询，并为每个选定的提供商创建一个更窄的 `ProviderQuery`。它执行页面大小限制，交叉领域成员关系，未包装的只有 Provider 的游标，并传递了 Provider 支持的常见排序。更改文本，排序或 Provider/Domain 选择使旧的游标无效。

### 模型提供方（Provider）

```python
class ContinuityProvider(Protocol):
    descriptor: ContinuityProviderDescriptor

    async def query(self, request: ProviderQuery) -> ProviderPage: ...
    async def preview(self, target: ContinuityTarget) -> ContinuityPreview: ...
    async def prepare(
        self, target: ContinuityTarget
    ) -> PreparedActivationLease: ...
```

`query()` 只返回摘要行。`preview()` 是懒惰的，可以切换。`prepare()` 验证目标并返回自有的不透明激活租约；它不以时态发布。租约可以一次消耗，并具有幂等的 `abort()`/`close()` 操作。取消，宿主校验失败或者一个未消耗的候选项必须释放它。

Provider 描述符声明：

- 一个稳定的提供商 ID，经验 ID，一个或更多领域 IDs，可选的初级领域 ID 以及用户的标签；
- 支持常见类型；
- 是否支持启动和位置激活；
- 恢复所需的提供商 implementation/profile 版本数据。

独立提供方通常声明一个领域。提供商总量可申报数。Harness 决不能强制一个集合连续性单元发明合成领域，只是为了满足路由。一个领域查询在它们的领域 ID 集交叉时选择一个提供商。Product/OEM 策略可能只标记一个集合提供商在全视图中可见或者当它的独立提供方也可见时隐藏它；Harness 不推断该显示为策略。

一个 Product/OEM 提供商可以执行 `query`，`preview` 和 `prepare`。然而，这些操作代表了不同的决定权：

```text
continuity.query
continuity.preview
continuity.prepare
```

这些是 audit/ownership 边界，不是三个单独强制执行的授权项。直接在其 `ProductRuntimePlan` 上申报 Product 默认；一个 OEM 层只有在它的 `RuntimeProfileLayerGrant` 允许 `continuity.provider_packs` 并携带单槽位权限 `continuity.provider` 时才能被整个槽位所接受。第5B 阶段不向 Plugin 或 Extension 发放该授权项。Product 桥保留规范 Session 决定权。

### 联合查询中心

`ContinuityHub` 是一个 Harness 机制，超过已经录取的提供方：

- 装配期间验证每个 Provider 已申报的 `experience_id` 是否与活动的 `ExperienceComposition` 匹配；不匹配为 admission/composition 诊断，绝不是运行时路由选择；
- 仅向选定的提供方播放查询；
- 按选定的常见类型合并页面；
- 返回稳定的提供商合格目标；
- 将一个提供商的 query/preview 失败隔离为诊断；
- 使用装有不透明/提供商光标和 query/composition 快照的有界复合游标；
- 从不打开会话记录，甲板或画布本身。

联邦呼救不能推进候选项的 Provider，而 Hub 没有发出。因此，每个 `ProviderPage` 在每件物品后都提供一个游标钥匙集。Hub 从每个 Provider 中获取绑定的候选项，并合并它们，并且只推进属于每个排放项的游标。未完成的候选项可能在下一页再次被获取，但不能丢失。有状态部署可以保留绑定的合并缓冲区作为优化，而不是正确性要求。

只有像 `updated` 或 `created` 这样的常态种类才能被联合起来。Provider 本地关联只在单提供商作用域中存在，除非未来的契约定义了可比的分数。Provider 的总顺序是 `(normalized_sort_value, opaque_id)`；中枢增加了 `provider_id` 作为最后的解围赛。时间戳是时区感知 UTC，由常见的类别契约宣布无效命令。UI 只提供所有选中的提供方支持的排序交叉点；`updated` 是强制性的，而 `created` 是可选的。

枢纽总是将光标包起来，包括一个 Provider。其游标记录号：

- 模式版本和到期；
- 标准化的查询哈希值；
- 经验 -- -- 装配和 Provider -- -- 设置指纹；
- 排序和方向；
- 每个 Provider 的索引 generation/snapshot 和最后发布的密钥集游标。

`index_generation` 在 rebuild/generation 互换上识别了已公布的索引代次和变更，而不是在每个普通的上升上识别。Provider 游标中还包含一个查询 snapshot/watermark，所以查询开始后写的记录不会动摇这个曲面。枢纽严格将记录的代次与 Provider 当前的代次进行比较；不匹配返回一个明确重新启动的结果。这些项目决定权新鲜度仍为 `ContinuityTarget.revision`，而不是代次页。

一个更改的查询，过期的代次，更改的快照契约或更改的 Provider 设置返回一个明确的重启结果，而不是静默地继续。失败的 Provider 保留其先前的游标，页面被标记为部分。在默认严格排序模式中，该页可能显示临时候选项，但不含规范 `next_cursor`；重试从先前的复合游标开始，因为失败的 Provider 可能包含一个更早的项目。未来的最好成绩模式可能仅与 `ordering_complete=False` 一起继续，并且不能按全球订单呈现其结果。穿越进程或信任边界的光标必须经过认证；仅局部光标可能经过结构验证，但仍有严格的大小，筑巢和页数限制。

Hub 的粉丝们同时在宿主下出场总体供给，每 Provider 截止时间和并发限制。查询和预览请求携带代次令牌；旧的代次的结果后期被丢弃，即使根本的屏蔽任务无法取消。搜索解跳，预览解跳以及承诺的激活有单独的取消作用域。

可移植页契约使部分和索引状态可观察到：

```python
ContinuityPage(
    items=...,
    next_cursor=...,
    provider_diagnostics=...,
    partial=False,
    ordering_complete=True,
    provider_states={
        provider_id: ProviderPageState(
            index_state=...,   # fresh | stale | rebuilding | unavailable | unknown
            index_generation=...,
            query_snapshot=...,
            diagnostic=...,
        ),
    },
    aggregate_index_state="fresh",
)
```

不可用的 Provider 不作为空成功结果表示。聚合状态只显示，绝不验证继续执行；光标使用每个 Provider 的代次。总数是可选的；渲染器必须支持一个未知总数。

预览是一个结构化的，有边框的，JSON-safe 投影的，而不是预发的终端文本：

```python
ContinuityPreview(
    target=...,
    revision=...,
    heading=...,
    sections=(...),            # text, key/value, artifact/file references
    stale=False,
)
```

Provider 拥有编辑和内容策略。终端，Web，plain 和 SDK 通道制成了相同的固定区段类型。Product 特有信息可能作为文本，key/value 或交付物引用出现，但常见的 UI 既不知道也不执行 Product 渲染器。

## 摘要、投影、与索引

### 权威数据留在领域中

会话记录，甲板，设计文档或 OEM 项目存储仍然是真理的来源。一个恢复接口读取可重建摘要投影，从未读取完整的持久化对象集。

Redis，SQLite，JSON 投影文件和远程搜索服务是可选索引执行。Redis 不是假设的权威会话记录存储。指数的丧失可能降低查询的性能，但不得失去领域对象。

### 通用消息封装

```python
@dataclass(frozen=True)
class ContinuitySummary:
    target: ContinuityTarget
    domain_ids: tuple[str, ...]
    primary_domain_id: str | None
    title: str
    updated_at: str
    created_at: str | None = None
    subtitle: str | None = None
    excerpt: str | None = None
    status: str | None = None
```

只有具有稳定语义的跨产品事实属于这个消息封装。Coding branch/worktree/model，呈现幻灯片 count/owner 和设计 canvas/team/type 不成为通用摘要字段。Provider 可能在懒惰预览中将它们暴露为被绑定的 key/value 行，而常见的 UI 则统一对待这些行。

可移植摘要中的时间戳使用规范化的 RFC 3339 字符串。进程内适配器可能将它们分析为 `datetime` 值以进行比较或渲染，但传输和索引编解码器仍然是 JSON-safe。

传输摘要是故意的最小数据。它包含有边框标题，字幕，节选，状态和时间戳，不全消息，工具输出，凭据或当前 Agent 目录的 `all_messages_text`。Provider 可以在其索引中保留私有搜索 token/document；载荷不是一个 `ContinuitySummary`。Product 数据治理策略必须在 Redis 或另一个远程索引中明确批准存储全文。默认远程投影是元数据专用。

契约为 title/excerpt 长度设定了限制，预览行数和大小，预览部分大小以及序列化的页面大小。查询，预览，并准备所有重复相同的 tenant/permission 能见度检查；明知不透明 ID 不会允许访问。

共享的消息封装是一个读取模型，而不是另一个会话记录模式。它不取代 `SessionSummary`；Coding 提供商将 `SessionSummary` 修改为其中。Agent 会话记录目录仍然是适配器以下的可重复使用的 Agent 配置指数。

### 增量更新与可重建索引

每个提供商拥有它的投影功能和索引新鲜度策略。Harness 可能拥有中性修订版本感知投影 - index 机制。连续性呼号契约需要非重建：

```python
try_query_index_page(query, *, cursor, limit)
    -> ProjectionPage(
        items,
        next_cursor,
        index_state,
        index_generation,
        query_snapshot,
    )
```

缺失，腐败或过期指数从不导致方法扫描决定权。它返回一个空的或最后验证的过期页面，其中有一个 `rebuilding`/`stale` 状态，并分别修正调度表。通过单音节修订版本 upsert/tombstone 或原子代次互换重建发布内容；较旧的重建无法覆盖较新的写法。Provider 直接消耗页面 API，而不是首先构建一个未绑定的列表。

所需行为：

- 先写入权威存储；
- 根据 Product 策略，索引更新可以是同步或排队；
- 每一份摘要记录来源修订版本或等同的新鲜度标记；
- missing/stale 指数可逐步重建；
- 打开 `/resume` 不同步重建所有根目录；
- 在背景修复完成之前，第一页是绑定和可用的；
- 预览只装入选中的目标，当选择变更时为 debounced/cancelled。

现有的 Coding APIs 尚未满足此契约：

- `list_indexed_session_summaries()` 通过扫描权威会话记录同步重建缺失，空或无效的索引；
- 当前的 JSON 索引将所有摘要行去序列化，没有游标；
- 当前全部根目录辅助函数列出根目录并构建完整的列表。

阶段 2 必须首先添加上面的不重建页查询。JSON 投影指数可能仍然是小规模的兼容性实现，但其全部文件成本必须明确。可缩放的实现需要一个可调用索引或代次 - caped 进程内投影。渲染首页 Coding 不得执行未绑定的 JSONL 扫描或逐个列出 Git 工作树。

`ContinuitySummary.target.revision` 是预测的来源修订版本，页面搭载索引 state/generation/query 快照。`prepare()` 重新验证修订版本对决定权；不匹配返回一个过期目标结果，并导致选定行的 UI 到刷新。Provider 无法证明新鲜度报告 `unknown`，从未证明 `fresh`。

## 通用呈现契约

V1 有意不执行动态 Product 列。共享恢复接口显示的只是稳定的跨产品语义：

- Domain/Provider 标识当一个以上可见时；
- 标题；
- 更新时间；
- 可选择创建的时间；
- 可选地位；
- 定界节录。

Harness 在 `ContinuitySummary` 中拥有这些含义。`harnesstui` 拥有他们的标准终端渲染，相对时间，全屏列表交互，loading/empty/error/stale 状态，呼号，搜索，预览以及快捷键帮助。Web，plain，and SDK 通道预测相同的固定字段。

Product 连续性适配器只将其领域读取模型映射到共同的概要和结构预览中：

```text
coding/continuity.py       # Agent SessionSummary -> common summary/preview
presentation/continuity.py # deck session -> common summary/preview
design/continuity.py       # canvas session -> common summary/preview
```

常见的页面没有 branch/worktree/model，幻灯片-count/owner 或 canvas/team/type 列，过滤器，自定义渲染器或 Product 快捷键。因此，不需要 UI 贡献项注册表，不需要导入 Product UI 贡献项。Product 特有的事实可能作为普通的受约束的 key/value 预览行出现；普通渲染器不解释它们的语义。

如果一个 Product 后来需要丰富的历史浏览器，它可能会在自己的领域目录之上执行 `coding/ui/history.py`，`presentation/ui/history.py` 或 `design/ui/history.py`。该专用页可能重新使用通用 TUI 原始物，但并非普通恢复契约的扩展，也不扩展跨产品摘要模式。

反应常见的终端契约是：

- 狭义：带有标题加 updated/Domain 上下文的双行卡；
- 介质：对齐的标题、更新和领域；
- 宽度：相同的普通列外加可选侧面预览；
- 简写：在减小结果之前隐藏预览和二次铬。

尺寸调整保留了查询，选定目标，呼出边框，滚动位置，并预览状态。选择有一个非色标记，errors/disabled 状态不依赖颜色，所有动作都是键盘可达的，在预览中仍然可以使用截图数据。

## 恢复体验

### 全屏幕接口

标准终端恢复接口是全屏式的，匹配了成熟 Coding 客户端所使用的交互模型。它包含：

```text
Resume
Search: [................................................]
Domain: [All | Coding | Presentation | Design]  Sort: [Updated]

  title                                      updated      domain
> ...

Preview/detail pane (lazy)

<resolved keybindings for resume, preview, close, and browse>
```

领域选择器在只安装了一个领域时被隐藏。Product 快捷键和 Product 过滤器不在此常见页面中出现。Git 措辞从未出现在普通页脚中。

"Full-screen"是指一个根目录级页面，接收完整的当前视口，而不是现有的 `bottom-exclusive` 接口，而不是请求进入终端替代屏幕。在启动时可以是 TUI 根目录。会话中，page/modal 宿主挂载在全宽和高度上，并恢复了先前的焦，选择状态和会话视图在关闭上。关闭也会取消未完成的查询并预览任务。Product 宿主一次性决定其 `TerminalSession` 是否使用替代屏幕。

这需要故意 TUI 扩展。如今 `ScreenSurfacePresentation` 只曝光 `bottom`/`bottom-exclusive`，而下框架则曝光 inline/overlay/modal 变体，但没有根目录页。阶段 1 在 `loushang.tui` 和 `harnesstui` 中增加了一个 `page` 呈现(或等同的有类型的页宿主)：它捕捉焦点，接收视口中的 100%，替换而不是部分覆盖会话渲染，并在关闭时恢复之前的视图。它没有通过重新给当前 `bottom-exclusive` 行为贴标签来实施。

搜索为 Provider - 旁置为默认。`harnesstui` 拥有输入，解弹，代次令牌，请求扳机和 loading/error 状态；它不会模糊过滤当前页面，除非 Provider 明确声明本地模式。Search/sort/Domain 变更重置游标型机车。装入另一页附件结果并保存选择 by `ContinuityTarget`，绝不按行号。初始加载，加载更多，过期结果，部分 Provider 失败以及未知的总量都是明显的视图状态。

共同交互使用动作 IDs 解决了现有的按键绑定机制。页脚帮助来自解析的绑定而不是硬编码的 `Space`，`Tab` 或控制键。V1 在普通页面中曝出无 Product 特有的动作或快捷键。

### 启动入口与会话内入口

同一连续性契约上有两个入口：

- `product --resume` 在创建空的活跃会话之前打开选择器；
- `/resume` 从主动体验推开全屏接口。

启动绝不能创建，然后丢弃一个占位符会话。它有一个真正的前会话初始化边界：

```text
resolve Product plan and process-scoped provider packs
  -> bind continuity providers without an active Product session
  -> run standalone continuity picker
  -> select target or exit cleanly on cancel
  -> resolve and validate target runtime/capability profiles
  -> prepare and activate the restored Product runtime
  -> bind the conversation UI
```

因此，Provider query/preview 必须在没有活动会话的情况下工作。启动激活失败留在拾货机中，带有可操作的诊断。在会话恢复中，用不同的宿主适配器重新使用相同的视图模型，并保持先前的运行时的可用性，直到候选项准备成功。

### 暂定会话物化

打开一个 Product 的主接口本身不会创建持久化连续性状态。新编的会话开始为**临时**：它有一个稳定的会话 ID，头稿，运行时绑定以及可选的计划中的存储定位器，但没有权威会话记录，file/lock/sidecar 或索引行。

在有用的内容之前产生的行政记录，例如初始模型或思维选择和启动诊断信息仍然在记忆中进行。第一个 Product - 宣告实现记录以原子方式与头一起生成决定权，阶段为记录，该阶段为记录。对于标准 Agent 会话记录配置，用户 Agent 消息或应用程序消息正在实现。已经装有保留记录的会话导入和叉口立即实现。

会话激活提交中退出或丢失的暂定会话会被丢弃，而无需存储删除。这是故意推迟创建，而不是"创建一个空的会话记录，然后清理它"：清理在退出上仍然会在进程崩溃后泄露空的决定权。`has_messages` 过滤仍然是对先前存在或错误的数据的防御，而不是主保留策略。

会话本地状态表是规范的：

| 场景 | 所需决定权和激活结果 |
|---|---|
| 退出直接来自空主接口 | 放弃临时会话；创建无决定权或索引行。|
| 从空接口打开 `/resume` 并取消 | 保持相同的临时会话；创建无决定权。|
| 从空的接口中选择一个历史目标，按 Enter | 先准备历史的候选项；在提交上丢弃临时会话并激活目标。|
| 历史候选项准备或激活前提交失败 | 中止候选项并保持暂定会话的当前值；不创建空决定权。|
| 从已实现的会话 A 切换为历史的会话 B | 保留 A，只有在其修订版本改变时才会发布其索引，然后激活 B。|
| 从未触及的历史会话 A 切换到 B | 预留 A 字节换字节，不推进更新时间或修订版本。|
| 选择当前活动的历史会话 | 将恢复视为禁用和禁用；不重新装入或处置相同的决定权。|
| 将内容添加到 A，然后切换到 B | Durbable 附加 A 的内容并更新其投影，然后激活 B。|
| 从 `product --resume` 开始 | 运行预选的会话选择器；从未构建占位符会话。|

`/resume` 命令本身是宿主控制输入，并不是实现会话记录。失败或取消的候选项从来没有变更，无论当前的会话是暂时的还是实现的。

### 激活事务

还有两个激活级：

1. **会话局部激活** 当目标属于活动 Product 运行时时使用现有的 `SessionOperationCoordinator`/`SessionTransitionHost` 路径；
2. **经验激活**是 OEM/Product 宿主在目标需要不同的领域运行时，Shell，工作区或通道绑定时拥有的。

Provider 描述符状态仅限能力限制。`prepare()` 返回 `in_place`，`relaunch`，`new_window` 或 `unsupported` 等特定目标处置，加上单用途候选项租约。

对于 V1 会话本地激活，Product 适配器执行 `PreparedActivationLease` 超越现有的会话操作模型：`prepare()` 阶段 `SessionOperationCandidate`，租约 `abort()` 代表候选项 rollback/cleanup 回调，成功消费通过候选项到 `SessionOperationCoordinator.run()`。租约型特意比具体候选项型更窄，因此未来的跨体验协调器可以提供另一个实现型，而不改变 Provider 契约。

现有的会话局部事务有四个可观察到的阶段：

```text
resolve provider-qualified target
  -> provider.prepare(target)
  -> pre-commit: validate, prepare candidate, persist/release policy
  -> commit: invalidate and dispose previous, set candidate current
  -> post-commit: activate and rebind channel/UI
```

失败状态被阶段分类：

- **prepare/pre 提交**：以前的会话仍为时态，候选项租约中止；
- **commit/invalidation**：当前值可能是 `None`；的会话不可用或部分处理，而从未公布的候选项则中止。Product 进入有类型的 recovery/fatal 状态，而不是假装会话健康；
- **post-提交**：候选项是当前值，而 activation/rebind 失败则产生由 Product 定义的退化状态和诊断。

当前的 `SessionTransitionHost` 切换是不可逆的：它在发布候选项，然后运行 activate/rebind 之前清除并处置了以前的会话。它没有承诺恢复以前的会话。候选项回滚只在成为当前值之前才适用。

所有激活都是宿主序列化的。修订版本不匹配生成一个有类型的过期目标结果并刷新选中的行。开始更新搜索或预览时，从未取消输入提交的激活。

在编制会话局部目标之前，Product 适配器将其提供商合格决定权引用与当前的会话引用。选择当前决定权返回一个不变的操作结果，而不是在同一存储键上构造第二个运行时。

如果未来的交叉体验状态转换需要真回滚，阶段 4 必须添加一个宿主协调器，分级新运行时和通道，以原子方式交换活性体验槽位，然后才清理旧体验。不应将现有的会话宿主描述为已经提供了事务。

一个不相关的目标无需恢复。Coding Product 可为另一个项目返回一个重新启动的动作；桌面 OEM 可能打开另一个窗口；一个聚合工作室可以切换工作区。提供商宣布支持，宿主选择策略。

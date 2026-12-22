# 能力依赖和挂载生命周期

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/capability-dependency-and-mount-lifecycle.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/capability-dependency-and-mount-lifecycle.md)（机器辅助翻译）

## 设计决策

Loushang 区分以下四个概念，不得将它们合并为单个注册表或图节点。

| 概念 | 含义 |
| --- | --- |
| 能力 ID | 由所属组件限定的稳定标识，例如 `harness.workspace` 或 `coding.lsp`。 |
| 能力组合包 | 由能力负责方装配的一组运行时、工具支持接口、资源和私有绑定接口，共同实现一项能力。独立选取且对模型可见的 Tool 定义仍由工具负责方提供。 |
| 挂载策略 | Product 据此决定何时请求能力，例如 `disabled`、`on_demand` 或 `always`。 |
| 已挂载能力 | 通过准入且已绑定到具体进程、租户、工作区、Session、轮次或 Channel 作用域的能力组合包。 |

因此，`coding.lsp` 标识的是能力，具体的活动挂载节点可用 `coding.lsp@workspace:<workspace-id>` 标识。若 Product 为某个能力 ID 公开挂载策略，架构文档可将该 ID 描述为“可挂载”，但不得将 ID 本身称为“挂载标识”。

## 两个关系图视图

静态计划和活运行时有关联但不同的节点：

```text
Capability Plan DAG                 Live Mount Graph

coding.lsp                          coding.lsp@session:session-42
  -> harness.workspace                -> harness.workspace@workspace:repo-123
```

- 一个 **能力计划 DAG** 节点是能力标识+它的负责方，已申报的作用域，版本为依赖要求，激活策略，并允许变更。
- 一个 **Live 挂载关系图** 节点是一个挂载的能力加上它所选择的 Bundle，作用域实例，代次，生命周期状态和绑定签名。
- `A -> B` 总是表示**A 取决于 B**。绑定向箭头前进；处置随箭头而进行。

Product，OEM，Plugin，软件包和 Extension 标识不是关系图节点。它们仍然是关系图职责归属、选择来源、来源信息、交付和准入事实。失去或拒绝提供商候选项属于解析追踪，而不是最终依赖图。

## 节点粒度

顶级的关系图记录负责方级运行时能力，不是每个方法，工具，提供商或者内部的服务。能力在拥有稳定契约，独立激活或绑定生命周期，负责方能够解释其状态以及有意义的依赖或变体语义时，适合顶级节点。

公认的目标顶级 Harness 能力 IDs 是：

| 能力标识 | 套装边界 | 具有代表性的内部方面 |
| --- | --- | --- |
| `harness.workspace` | 与 Product 无关工作区访问和授权执行 | 读取、列表、搜索、写入、编辑、授权的进程启动 |
| `harness.resources` | 资源发现、激活和能力项装配 | 资源运行时，提示词节，技能激活，来源项目查找，收录 Tool/Command 包快照引用 |
| `harness.session` | 与 Product 无关 Session，会话记录，上下文，相互作用和连续性机制 | 会话存储，会话记录配置，压缩，侧问，连续性提供方 |

这是公认的顶级能力预算，而不是声明，每行已经来源备份，而不是禁止聚焦 Harness 模块。生成的能力目录记录当前角色完成扩展接口。第四层顶层 Harness 能力需要独立拥有的生命周期和无法表示为现有能力的面值或贡献的已显示的需要。

已被接受的目标 Coding 特有的可挂载能力 IDs，已经以当前 Coding 常数为代表，是：

| 能力标识 | 套装边界 |
| --- | --- |
| `coding.lsp` | 语言服务端声明准入，选择，文件同步，生命周期，语义查询，诊断信息和带类型的工具运行时支持 |
| `coding.arch` | 仓库架构分析器，导入关系图事实，架构查询，诊断信息和带类型的工具运行时支持 |

LSP 主管，文档，诊断收件箱，个人分析器，`interaction.side_question`和 `prompt.sections` 不能仅仅因为集中了实现负责方而成为顶级节点。除非后期的决策证明是独立公用生命周期，否则它们仍为 Bundle 内侧或 Runtime 配置绑定面。能力 Bundle 可能暴露一个带类型的工具运行时支持面，但一个单独选择的对模型可见的 `ToolDefinition`，模式和注册属于工具定义/贡献负责方。这种同级模块 `tool_pack` 会消耗挂载的能力侧面，并且只在可用 Product Session 的情况下才能可见；它不会成为关系图节点或能力代次注册。`harness.resources` Tool/Command 包的侧面为只读装配引用，以精确负责方接收快照。资源负责方只解决资源标识和字节；它不承认工具模式，创建工具代次或者注册对模型可见的工具。工具负责方型独资拥有 `tool_pack` 准入型，`ToolDefinition` 型，模式型，代次型，注册型和停用型；Command/Presentation 负责方有类似的命令边界。

## 依赖与分面视图

依赖使用稳态能力 IDs。`port`，`adapter`，`provider`，`factory` 等术语描述实现线条，不得作为公用依赖标识出现。

```text
                                     # accepted target Harness composition
harness.model_input -> harness.session
harness.session -> harness.resources
harness.session -> harness.workspace

coding.lsp  -> harness.workspace
coding.arch -> harness.workspace
coding.arch -. optional .-> coding.lsp
```

`harness.model_input -> harness.session` 已经执行，因为持久化 Model 输入通过一个声明的依赖消耗了被采纳的会话记录三元。
`harness.session -> harness.resources` 由版本 4 Session Provider 及其焦点资源使用方执行。因此，资源位于 Model 输入依赖闭合中，而不是对等根目录中。同一 Provider 现在宣布一个可选的集合 Workspace 要求，并曝光单独的工具和进程使用方。Coding 从被获准的 Workspace Provider 中意识到这个边缘；通用产品省略可选节点。因此，计划两个只有 `harness.model_input` 作为根目录。

所显示的可选 `coding.arch -> coding.lsp` 语义边缘被接受的目标架构，而不是 Current PLC7 线程。当前的 LSP 方面不构成中性语义事实协议，因此 Arch 只声明它的 Workspace 要求。后期的变更必须首先引入狭义的使用方负责的事实端口和 LSP 适配器，然后添加一个带类型的可选的要求。Arch 已经能够独立使用；不存在环境查找或回退构造。

粗关系图标识不给粗决定权。使用方分别声明一个窄面视图：

```text
CapabilityRequirement(
    capability="harness.workspace",
    facets=("read", "process.launch"),
    compatible_contract="1.x",
)
```

每个能力和导出面视图都有负责方版本的契约。依赖要求宣布一个兼容的契约版本或范围；规划器在构建前拒绝一个不兼容的要求。实现版本识别一个选定的提供商，不取代依赖契约版本。

Facets 限制准入和带类型的注入，但不创建更多的 DAG 节点。同样的区别适用于要求：

| 要求类别 | DAG 边缘？| 示例 |
| --- | --- | --- |
| 受管能力依赖 | 是 | `coding.lsp -> harness.workspace` |
| 注入的窄接口 | 否 | 工作区读取器或核定启动器协议 |
| 权限或权限 | 否 | `filesystem`、`model`、`network` |
| 配置或范围值 | 否 | cwd，Session id，模型选择 |
| 贡献项 | 否 | 工具，命令，分析器，服务端定义 |

Harness 授权，审批协调，Sandbox 强制执行，限量，审计和清理仍然是适用的 Harness 能力不可通行的内部。它们不能仅仅为了使关系图在视觉上完整而外部可替换的关系图节点。

## 内部绑定分面

能力 Bundle 可能拥有更为详细的形状的私有绑定面，作用域和刷新语义。当前的 `RuntimeCapabilitySlot` 库存是绑定机制。例如

```text
harness.resources
  resource.runtime
  prompt.sections
  skill.activation
  tool.packs
  command.packs

harness.session
  conversation.store
  agent.transcript_profile
  context.compaction
  interaction.side_question
  resource.composition
  workspace.tool_operations
  workspace.process_launch
  continuity.provider_packs
```

这些方面可能保留 Runtime 配置快照和重点诊断信息。它们不会扩展公认的目标能力 DAG，而一个贡献侧问提供商的 Extension 不会成为节点。拥有的 Bundle 承认并解决了候选项，然后向上投射一个总节点状态。

顶级的挂载作用域和代次描述的是对负责方可见的 Bundle 绑定，而不是每个私有面的强制常见的生命周期。Session 作用域内的 `harness.resources` 套装可能持有租约到其工作区瞄准镜，密封 `resource.runtime` 面，而其提示词，技能，工具软件包和命令软件包的侧面仍然保持 Session 作用域内的和轮次可更新。同样，`harness.session` 也可以通过稳定的引用或租约消耗进程作用域连续性包。Bundle 号安全边界号机上不得捕捉寿命较短的具体面值。

Facet 快照和代次因其聚焦的选择和刷新状态而仍然是权威。只有当公共 Bundle 绑定签名变更时，总和挂载代次变更；一个内部的轮次刷新被预测为面值状态，不会发明另一个顶级节点或者静默取代挂载的能力。

## 规划与绑定生命周期

目标装配生命周期是：

```text
declare Capability Plan
  -> validate dependencies and authority ceilings
  -> bind bootstrap dependency closure
  -> discover data-only Extension contributions
  -> admit and resolve the final plan and internal facets
  -> reconcile by binding signature
  -> bind only new or changed final nodes
  -> commit and seal the live Mount Graph
```

初始化根目录绑定其过渡的依赖闭合而不是手持的列表。最终化只有在能力标识，作用域实例，选择 implementation/configuration，依赖要求，兼容契约版本，选择工厂 identity/version，相关来源信息以及一个负责方提供绑定输入指纹形成相同的绑定签名时，才会重新使用现有的节点。

绑定输入指纹必须严格、确定地覆盖所有可能改变运行时实际值的工厂输入，例如持久化模式、Session 目录标识、工作区标识或被引用运行时的稳定代次。指纹不包含凭据和任意活动对象。若能力负责方无法提供完整且稳定的指纹，则该能力不得复用签名。

一个不变的能力不能仅仅因为 Extension 发现发生在初始化和 Session 创建之间而两次构造。最终的能力在最终解析之前不构建。如果一个 Extension 尝试要替换一个已经需要发现 Extension 的能力，负责方必须要么在绑定之前使用声明仅使用发现，将能力归类为非 Extension - 可替换的初始化基础设施，要么定义单独的明确热置换契约。偶然的双重构造不是有效的解析策略。

最终化是构造事务，而不是轮次边界重置。它在发布新关系图之前创建增量，在失败或取消上滚动回新创建的节点，并在提交之后才封存 Session - 扫描节点。提交之前的取消是一个事务的中止：以前发布的代次仍然为权威，新创建的增量是逆向处理的。回滚开始后，清理运行到清理屏蔽下完成；其它取消请求被记录，但不能跳过自有的清理。原子发布之后的取消遵循正常的作用域负责方取消和处置契约，而不是追溯回滚提交的代次。Runtime 热置换仍然不支持，除不持有所有权的能力明确宣布一个稳定的引用或依赖的闭合重置契约。

## 依赖与生命周期校验

如果 `A -> B`，B 必须在 A 之前可用，并且必须超过或共享 A 管理的生命周期。进程扫描节点无法捕捉 Session - 扫描依赖。一个密封的节点不能捕捉轮次可更新的具体对象，除非它使用一个明确的稳定引用或者参与同一个依赖闭合刷新事务。

规划至少必须拒绝：

- 未知的能力 IDs 或方位；
- 依赖周期，全周期为路径；
- 作用域，刷新边界或 bootstrap/final 阶段反转；
- 缺少所需的依赖；
- 实现要求在负责方 -- -- 申报的正面上限之外；
- 未申报的跨产品运行时依赖。

跨产品 Work 或交付物的转移仍然是 Product 移交。一个更高层次的应用程序装配根可以协调多个 Product 关系图到 Harness 契约，但一个 Product 关系图不会轮次另一个 Product 标识进入一个内部节点。

初始目标在 Product 图之间并不共享一个实时的挂载的能力对象，仅仅因为其作用域标签匹配。每个关系图拥有其绑定并独立发行。Cross-关系图集合需要单独的公认作用域拥有的集合，租约，引用计算以及最后处置契约；只读关系图目录不是那个生命周期负责方。

## 管理职责归属

没有全球可变的 DAG 管理器或服务定位器。职责的划分如下：

| 负责方 | 职责 |
| --- | --- |
| `RuntimeCapabilityGraphPlanner` | 纯计划构造，依赖闭合，地形顺序和校验诊断信息 |
| `RuntimeCapabilityGraphBinder` | 事务式绑定、签名复用、失败或取消时回滚、按逆序释放资源，以及使代次失效 |
| `RuntimeCapabilityGraphRuntime` | 实时挂载的能力状态和作用域负责的租约 |
| `RuntimeCapabilityGraphProjector` | 只读快照，解释，撞击路径，并编辑生命周期事实 |
| 可选关系图目录 | 只读多个 Product/runtime 实例的关系图快照集合 |

产品拥有他们的能力 IDs，挂载策略，Product——特定的依赖边缘，准入和呈现。Harness 只拥有与 Product 无关关系图机制和 Harness 能力 Bundles。Harness 不能使用导入 Product 软件包，也不能将一个 Product 仅对计划解释为关系图。

## 诊断信息与观测结果

选择诊断信息和关系图诊断信息仍分开：

- **解析追踪** 解释来源、权限、兼容性和确定性策略接纳、拒绝、输掉和选择候选项；
- **关系图计划诊断** 解释未知的依赖、周期、作用域或阶段倒置以及缺失的方面；
- **绑定事实** 报告 `planned`、`waiting`、`creating`、`bound`、`blocked`、`failed`、`disposing` 或 `disposed`，连同其依赖路径和回滚结果。

至少，一个预测的实时节点记录 Product id，能力标识，作用域和作用域实例标识，代次，选择了 implementation/version 和来源信息，请求面视图，生命周期状态，并编辑了失败代码。Raw 凭据，命令，环境值，提供商对象和任意配置不是观测结果载荷。

有用的只读操作是：

```text
snapshot(graph_id)
explain(capability_id)
dependencies(capability_id)
dependents(capability_id)
impact(capability_id)
```

多个产品发布单独关系图快照。由 Product id、runtime/scope 实例、代次和能力标识汇总键；它不会将多个 Product 配置合并成一个权威配置。

## 影响与取舍

- Product 关系图仍然小到足以解释，而焦负责方则保留内部的生命周期精度。
- 能力 IDs 在替换一个提供商，适配器或私有模块时保持稳定。
- 只注入所需的最小接口，既限制权限，又避免 DAG 的规模急剧膨胀。
- Extension 发现和最后的提供商选择不再需要每一个不变的能力重新绑定。
- 更精细的 Runtime 配置槽位目录作为内部选择和快照机制仍然有用，而不是成为公开的 Product 架构关系图。

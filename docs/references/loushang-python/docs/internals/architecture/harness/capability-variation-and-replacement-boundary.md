# 能力的变体选择与替换

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/capability-variation-and-replacement-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/capability-variation-and-replacement-boundary.md)（机器辅助翻译）

## 设计决策

Loushang 将运行时配置绑定形状与行为变体语义。这些契约彼此正交，不得合并为一个枚举或一条解析规则。

每个 `RuntimeCapabilitySlot` 宣布一个绑定形状，允许贡献来源，生命周期作用域，刷新边界和选择冲突行为：

| 绑定结构 | 选择规则 |
| --- | --- |
| `single` | 最多保留一个最后被接纳的选择；刷新遵循槽位的申报边界 |
| `exclusive` | 最多保留一个最后被接纳的选择，并需要密封的刷新边界 |
| `ordered` | 在确定性顺序中保留单独的 implementation/version 标识，替换同一标识中较早的选择 |
| `append_only` | 按确定性顺序保留每个被接纳的选择，包括重复的标识 |

可执行文件变体接口单独声明其解析值的相互作用。Product 专用密封的槽位不需要暴露外部变体接口。`Override` 只是一个总括术语；它从来不是一个足够的解析规则。

三个可执行文件装配语义是：

| 语义 | 基数 | 解析规则 | 典型用途 |
| --- | --- | --- | --- |
| 聚合贡献 | 零或以上 | 承认每个兼容的条目并决定性地结合 | 工具，命令，服务端定义，独立钩子 |
| 有序拦截 | 在一个操作或提供商左右为零或以上 | 使用已声明的错误策略构建一条明确的顺序链 | 策略拦截器、追踪、度量衡、缓存 |
| 完全替换 | 0 或每槽位有一个活动提供商 | 应用自有接口的显式确定性选择规则；只拒绝未解决的模糊性 | 审批解析器、模型提供商、存储或通道适配器 |

装饰(英語：Decoration)是受限的"有序拦截"案例，它包着一个已经解决的能力，而不获得它的选择，决定权或生命周期职责归属。资源 Overlay 是一个单独的数据合并语义：它可能按照有文件记载的优先级顺序影子一个相同的标识资源，但它不是可执行文件提供商的替换。

两轴之间没有一对一的映射。`ordered` 槽位可绑定总贡献输入编辑器或有序拦截处理流程。`single` 或 `exclusive` 槽位可以绑定一个提供商，但准入和接口契约可以决定 Product，OEM，Extension 或会话来源是否可以替换它。Extension 可以由 Plugin 携带，但 Plugin 标识不是运行时配置来源。`append_only` 是一种选择保留规则，而不是权限来执行每个保留贡献项。

Runtime 能力槽位与顶级能力标识之间也不存在一对一的映射。槽位可能是一个在宽轴能力套装内的负责方私有绑定 Facet。变位语义仍然统治着这个面，而顶级的能力依赖图记录则只有稳定的负责方级能力标识及其聚合的挂载能力状态。

## 契约职责归属与依赖方向

状态契约可以不导入上游领域词汇的层拥有契约：

- Product 语义端口仍然是 Product 负责。例如，Coding 拥有一个未来的 `LanguageServiceProvider`，因为语言服务端行为，文档同步，语义操作是 Coding 关注。
- 与 Product 无关机制端口仍为 Harness 负责。例如，`AuthorizedProcessLauncher` 是一个 Product 可能消耗的 Harness 能力。
- 外侧的 Product 或平台装配根选择具体提供方，并注入绑定它们所需的窄能力。

由此产生的来源依赖仍然是单向的：

```text
Product provider -> Product port and Harness public capabilities
Harness          -X-> Product package or Product vocabulary
```

Harness 可以在运行时上引用一个被注入的对象，而不会产生反向的来源依赖。它不得通过生成导入路径而发现 Product 实现，检查 Product - 只检查类型，Product 标识上的分支或要求 Product 注册表解释注入的契约。

## 装配生命周期

可替换能力遵循一个阶段生命周期：

```text
discover -> admit -> resolve -> bind -> dispose
```

- **Discover**读作描述符和兼容性元数据，不创建实时服务或获取执行权限。
- **附录**适用 Product、OEM、信任、版本和执行策略。
- **溶解** 产生一个确定性和可解释的选择或有序的装配。连续性关键选择属于解析的 Runtime 配置或其持久化快照中。
- **Bind**从狭义的不可变上下文构造了有瞄准镜的活体。它不能将完整的运行时作为服务定位器交给一个 Plugin。
- **处理** 以绑定顺序倒置的方式释放提供方。进程 -，Product -，Session -，工作区和文档范围职责归属必须明确。

发现顺序不是选择策略。在边界定义行为时，优先权可以命令被获准的集合或拦截器条目，但优先权不得默默地在模棱两可的排他性提供方之间作出选择。

## 安全替换前后的保护措施

Product 变更和 Plugin 携带的会费由不可通行的 Harness 不变量以外组成：

```text
Product-selected provider
  -> Harness public capability
     -> authorization / approval / sandbox / limit / cleanup enforcement
        -> private mechanism
```

允许替换者可在宣布的执行配置上限内替换变更 Product 行为或策略。这可能会增加更严格的检查。它不能移除授权，绕行审批协调，禁用必需的封装，扩大由宿主负责的限制或将清理职责归属从 Harness 生命周期中带走。

因此，审批解析器可以是被获准的独家替换，而授权网关，不可变执行范围，重新验证和清理不变量仍然不可替换。同样，只有在拥有的边界明确暴露了信任的扩展接口时，信任的平台才能替换后端。后端的替换不是普通的 Plugin 的对称。

## 注册和冲突规则

每个可替换或可堆叠的接口声明：

- 稳定能力或槽位标识符；
- 其 Runtime 能力形状为配置约束时；
- 变更暴露时其行为装配语义；
- 兼容契约版本；
- 允许 Product、OEM、平台、Extension 或会话来源以及任何需要的 Plugin 来源信息；
- 生命周期作用域和刷新边界；
- 确定性命令有意义时的命令；
- 重复、模糊、失败和回退行为。

注册表必须拒绝自有语义不能结合的重复标识。独家替换需要明确 Product，OEM 或平台选择规则。运行时配置 `single` 槽位可以使用其宣布的 source/layer/selection 优先；另一种接口可能要求一个命名为提供商或拒绝相竞的候选项。这些策略不使用附带导入或发现顺序。回退提供方由槽位负责方选择，在已解析的配置和诊断信息中可见。

## 顶层能力与内部分面

公认的目标顶级 Harness 能力 IDs 是 `harness.workspace`，`harness.resources` 和 `harness.session`。公认的 Coding 目标 -- -- 具体的可挂载能力 IDs 是 `coding.lsp` 和 `coding.arch`；匹配 Coding 常数已存在。通用的规划器，绑定器，sive 挂载 Runtime 和投影器被执行，而生成的 [Harness 能力目录](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/capability-catalog.md) 记录目标套装目前则有完整的来源备份定义 / Provider / 使用方扩展接口。

被接受的目标能力依赖图有意保持比当前 Runtime 配置库存更紧的状态：

| 顶级能力 | 具有代表性的内部 Runtime 配置方面 |
| --- | --- |
| `harness.resources` | `resource.runtime`、 `prompt.sections`、 `skill.activation`、 `tool.packs`、 `command.packs` |
| `harness.session` | `conversation.store`、 `agent.transcript_profile`、 `context.compaction`、 `interaction.side_question`、 `continuity.provider_packs` |
| `harness.workspace` | 工作区访问和授权的执行方面；授权，Sandbox，审计，限值，清理仍为内部不变量 |
| `coding.lsp` | 由 Product 负责的 LSP 目录、选择、主管、文件、诊断、查询和工具方面 |
| `coding.arch` | Product 自有分析器，导入关系图，诊断，查询和工具方面 |

Extension 可以促进一个被宣布的面，如 LSP 服务端定义，架构分析器，工具包或侧式问题提供商。Extension 和贡献不是关系图节点。一个完整的包厢替换是一个单独的，更高的决定权接口，必须被能力负责方明确承认。

粗能力标识不拓宽决定权。依赖类
`coding.lsp -> harness.workspace` 只能请求受限的读取或进程启动分面视图。要求的方块仍然是准入和有类型的注入元数据，而不是额外的节点。

## 标准运行时能力语义目录

这种内侧盘点将规范词汇术语应用于标准 Harness 运行时槽位。它不是顶级的能力依赖图，也不是第二个词汇：术语定义留在 [Product 和 OEM 词汇表](../../glossary/loushang-product.md)，而 `src/loushang/harness/runtime/_profile_standard.py` 仍然是当前槽位键，形状，作用域，刷新边界和来源上限的代码决定权。

**槽位语义** 描述了替代约束执行如何相互作用。**记名语义** 描述选定实现随后消耗的数值。保持这些列的分离可以防止有序的提示词路段或能力包的集合被误认为权限绑定多个输入编辑器执行。

| 标准槽位 | 职责边界 | Current 配置契约 | 槽位语义 | 嵌入语义 | 对齐状态 |
| --- | --- | --- | --- | --- | --- |
| `conversation.store` | Harness 会话与会话记录运行时 | `single`; Session; 密封；Product/OEM | 完全替换 | 无 | 可执行文件：配置优先选择一个存储实现。|
| `agent.transcript_profile` | Harness 会话记录运行时 | `single`; Session; 密封；Product/OEM | 完全替换 | 无 | 可执行文件：配置优先选择一个会话记录配置。|
| `context.compaction` | Harness 上下文与会话记录运行时 | `single`; Session; 轮次; Product/OEM/Extension/会话 | 完全替换 | 无 | 可执行文件：配置优先选择一个轮次可更新的实现。|
| `resource.runtime` | Harness 资源 | `single`; 工作区; 密封；Product/OEM | 完全替换激活运行时 | 资源被接纳的 `ResourceBundle` 内重叠 | 可执行文件; 提供商和数据覆盖轴仍然分开。|
| `prompt.sections` | 带有 Harness 装配机制的 Product 提示词策略 | `single`; Session; 轮次; Product/OEM/Extension/会话 | 完全替换输入编辑器 | 接受的 `PromptSection` 值的贡献 | 连接：完全一个输入编辑器绑定，而其输入区段仍为定序集合。|
| `skill.activation` | 带有 Harness 资源机制的 Product 激活策略 | `single`; Session; 轮次; Product/OEM/Extension/会话 | 完全替换 | 一个选中的策略转换已接受的资源绑定 | 可执行文件：完全一个激活运行时绑定。|
| `tool.packs` | Product 工具策略与 Harness 包装配 | `single`; Session; 轮次; Product/OEM/Extension | 完全替换输入编辑器 | 接受的 `CapabilityPack` 值的贡献 | 对应：完全一个输入编辑器绑定，而被允许的软件包仍然是定购的聚合物。|
| `command.packs` | Product 命令策略与 Harness 包装配 | `single`; Session; 轮次; Product/OEM/Extension | 完全替换输入编辑器 | 接受的 `CapabilityPack` 值的贡献 | 对应：完全一个输入编辑器绑定，而被允许的软件包仍然是定购的聚合物。|
| `interaction.side_question` | Product 交互端口和 Harness Session 绑定 | 可选 `single`; Session; 密封；Product/OEM/Extension | 完全替换 | 无 | 可执行文件：Coding 在发现，配置优先选择一个工厂后承认活跃的 Extension 声明，Session 拥有它的 cancellation/disposal。|
| `continuity.provider_packs` | Harness 连续性装配 | 可选 `ordered`; 进程; 密封；Product/OEM | 聚合贡献 | 每包贡献一个或一个以上的连续性提供方 | 可执行文件：所有按配置顺序组成的解包和重复的提供商标识均被拒绝。5B 阶段在不打开槽位的情况下添加便携式导入契约，输入 Extension。|

目前没有标准运行时槽位被归类为有序拦截。Extension 路由拦截器链是一个单独的可执行文件接口，必须保留自己的订单，错误和委派契约，而不是借用 `ordered` 运行时槽位的语义。

`RuntimeCapabilitySlot.variation_semantic` 是本分类的可执行文件代码决定权。槽位，承认非 Product 来源或保留多个值必须声明。Shape/semantic 兼容性在槽位构造时被验证，语义保留在新的运行时配置快照中。没有添加字段的遗留模式 v1 快照仍然可以读取，并在恢复校验期间与当前的 Product 契约实现正常化。

没有标准槽位宣布自动提供商回退。Product 默认是基线选择；被获准的较高优先级的独占替代物可以替换，但绑定失败并非沉默的重试基线。采用这种回退需要单独申报失败策略、持久化来源信息和生命周期测试。

Live Extension 刷新没有热置换一个关系图负责的 Provider。Product 通过最初使用的相同的纯准入和解析规则对候选项声明快照进行预测。候选项发现或激活之前，使用有类型的重启需要的诊断的更改有效的关系图 Provider 输入失败；不变的投影继续通过现有的 Extension/Resource 代次事务而不改变挂载代次。附属闭合重置仍然是单独的，未执行的契约。Coding 因此拒绝一个最初挂载的由 Extension 负责的资源 Provider，而不是假装一个后来的删除，可以在没有初始的 Product 解析器输入的情况下被验证。

## 在 Coding 语言服务中的应用

未来的 Coding H3 语言服务设计应采用决策如下；这是一个职责归属实例，而不是 H3 被执行的声明：

| 接口 | 契约负责方 | 已获准来源 | 语义 |
| --- | --- | --- | --- |
| `LanguageServiceProvider` | Coding | Product，如果稍后打开，加上明确获准的 OEM 或 Extension 层 | 支持选项完成提供方时的独置替换 |
| 语言服务端定义 | Coding | Product 和扩展由被接纳的 Coding 插件携带 | 拒绝重复服务端标识的缴款总额 |
| 追踪、衡量标准或缓存包装 | 拥有 Coding/Harness 集成边界 | Product/OEM/Extension 已宣布，适用时为 Plugin 来源信息 | 不拓宽决定权的装饰 |
| `AuthorizedProcessLauncher` | Harness | 执行作用域绑定从 Harness | 注入公共能力，而非 Coding 替换槽位 |
| 授权，要求的沙箱，限制和进程清理 | Harness | Harness 仅 | 不变量强制执行，不可替换为 Coding Plugin |

Coding 装配根将所选语言提供商绑定为执行作用域绑定的 `AuthorizedProcessLauncher`。Harness 从不导入的提供商或解释 LSP 方法。

当前的进程 Hosting 边界型机车故意不公开 `ProcessBackend` 型，传输 API 型或具体宿主。此决策绝不能用来推断这样的扩展点。后期的后端扩展接口则需要自己的边界决策和信任模型。

## 后果和不在范围内的事项

- 产品可以不用叉 Harness 机制来替换语义提供方。
- Plugin - 携带的贡献项只能通过 Product/OEM - 接收的接口参与或装饰。
- 解析是可以诊断的，因为语义，负责方，所选的来源和回退是明确的。
- 安全敏感的机制即使在策略或提供商执行方式各异时仍保持集中执行。
- 这款决策不创建通用的 Plugin 基级，全球服务定位器，公用进程后端，跨 Session 提供商集合或隐含的动态导入常规。

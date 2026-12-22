# Loushang 产品与 OEM 术语详解

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/glossary/loushang-product.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/glossary/loushang-product.md)（机器辅助翻译）

本表定义 Loushang 架构文档和实现中使用的 Product、OEM、软件包、插件及能力组合的规范术语。 编写 Product、Harness、OEM、资源和启动接口文档时，应统一使用这些术语。

本表界定术语及其适用范围。 其中描述的发现、注册和路由机制未必都已实现。 当前实现状态以相应的架构边界文档和代码为准。

讨论时使用的中文名称见[中文术语对照表](./loushang-product-zh.md)。

## 核心概念

```text
Platform CLI or OEM CLI
  -> Platform Host
  -> OEM Profile
  -> Product Registry
  -> Product Router
  -> Product Factory
  -> one active Product Runtime per Product Session
       -> Product Kernel
       -> admitted Capability Packs
       -> activated Product Capability Bundles
       -> Product-approved Plugin contributions
```

Harness 提供与具体产品无关的机制。 Product 提供领域语义、默认值与策略。 OEM 选择 Product 并叠加配置。 Plugin 只有通过 Product 和 OEM 准入后才能贡献可选资源或行为。

## 核心概念所在维度

核心术语命名了不同的架构维度，不得互相替代：

| 任期 | 尺寸 | 核心问题 |
| --- | --- | --- |
| Product | 领域标识 | 这 Session 有什么一致的领域经验？ |
| OEM | 平台选择和叠加 | 哪个产品，默认值，策略，资源和品牌是这个发行选择的？ |
| 能力 | 运行时装配 | 运行时必须绑定什么叫能力？ |
| Harness 能力 | 共享机制职责归属 | 与 Product 无关契约还是机制是 Harness 拥有的？ |
| 软件包 | 分发和物化 | 软件或资源是如何交付的？ |
| Plugin | 可选标识与激活 | 哪些清单支持的来源贡献可以独立接受和启用？ |
| Extension | 可执行文件或声明式贡献 | 哪些可选行为输入定义的扩展接口？ |

运行时关系是：

```text
OEM selects and overlays Products
  -> Product declares and binds Capability Slots
     -> Harness supplies Product-neutral Harness Capabilities
     -> admitted Plugins contribute resources or Extensions
```

分布是一种正交关系：

```text
Product Package  -> registers a Product
OEM Package      -> provides an OEM Profile and optional overlays or Plugins
Resource Package -> distributes resources and optional Extensions
Plugin           -> gives optional identity and activation to a contribution source
Extension        -> contributes behavior to an admitted runtime surface
```

## 平台与启动模型

### 平台（Platform）

可安装且可运行的 Loushang 系统，可以发现，注册以及宿主一个或多个产品。 平台本身不是领域 Product。

### 平台宿主（Platform Host）

拥有 Product 发现，OEM 选择，Product 路由的进程级装配根型，共享进程型或租户服务型以及运行时型处置。

平台宿主可能暴露一个 CLI，TUI，RPC，web，嵌入式或其他通道。 它不提供 Coding，PPT，Research 或其他领域语义。

### AppHost／应用宿主

逻辑平台宿主角色中被接受的顶级物理负责方。 `loushang.apphost` 拥有跨产品 catalog/routing，规范每 Session Product Runtime 绑定，部署配置选择和进程级释放订单。" 平台宿主 " 仍然是逻辑角色；" AppHost " 命名其 Loushang 架构作用域和软件包。

AppHost 核心不拥有 Product 语义，Harness 机制，AppServer 传输，AppService 协调，Hosting 进程生命周期或呈现。 可选托管和启动器适配器组成这些同级模块契约不合并他们的负责方。

### 平台 CLI（Platform CLI）

中性 `loushang` 命令入口。 它解决明确选择或配置的默认 OEM 和 Product，然后通过注册的描述符和工厂解决代表启动。

平台 CLI 不应从未验证的字符串中得出 `loushang.<oem>.cli` 等导入路径。 注册和信任在加载前进行。

### OEM CLI／OEM 品牌命令

OEM-branded 命令入口，如 `acme`，以预定或可选择的 OEM 配置启动相同的平台宿主。

OEM CLI 是发出接口，而不是单独的运行时架构。 它应该使用调用共享的平台初始化，而不是复制 Product 启动，注册，会话或者处理机制。

### 缺省 OEM（Default OEM）

请求没有指定 OEM 时选中的 OEM 配置。

一个默认是配置，而不是代码职责归属。 选择默认 OEM 绝不能使中性平台导入变成一个硬码的 OEM 模块。

### 缺省 Product（Default Product）

OEM 或平台发出时用户未明确选择的 Product。

例如，一个 OEM 可以将 `coding` 定义为它的默认 Product，同时也可以使 `ppt` Product 和一个 `ppt-authoring` Product 能力 Bundle 可用。

## 产品模型

### 产品（Product）

领域特有 Loushang 体验，拥有自己的目标，语言，完成标准，提示词，能力默认值，策略，上下文行为，交付物语义，会话兼容性，命令，配置和呈现。

例子包括 Coding，PPT，Research，设计，Cowork 以及 Environment。

Product 不仅仅是技能或工具的集合。 它拥有将这些能力组成一个连贯的运行时所需的领域决策。

### Product 内核／产品内核（Product Kernel）

不可减少的由 Product 负责的语义和策略，不能仅仅因为另一个 Product 可以重新使用周围的机制而迁移到 Harness 中。

Product 内尔包括领域目标，系统提示词内容，能力选择，上下文突出，压缩和摘要策略，风险和审批默认值，交付物语义，会话兼容性以及 Product 呈现。

### Product 适配器／产品适配器（Product Adapter）

将一个 Product 克内尔绑定在 Harness，Agent，Work，Channel，TUI 以及其他共享的机制上的代码。

Product 适配器应该保持小幅，因为共享机制改进了，但它必须保留 Product 独占性语义和策略。

### Product 包／产品包（Product Package）

可安装的软件发行，提供 Product 描述符，Product 工厂，Product 适配器以及任何内置的 Product 资源。

Product 软件包可以是第一当事方，也可以独立分发。 安装不自动给予激活或信任。 Product 软件包区别于当前的资源面向软件包和 Plugin 抽象。

### Product 描述符（Product Descriptor）

一个 Product 只使用数据注册记录。 它识别 Product 及其兼容性边界，而不构建实时的运行时。

Product 描述符至少应包括一个稳定的 `product_id`，显示名称，Product 版本，支持的 Product API 版本，工厂引用，并声明为兼容性或宿主要求。

### Product 工厂（Product Factory）

Product 提供工厂，从被接纳的平台，OEM，工作区，通道和会话上下文中生成 Product Runtime。

工厂拥有 Product 组装。 Product 发现和 Product 选择不构造实时的 Product 服务为副作用。

### Product 注册表（Product Registry）

入院 Product 描述符的确定性目录可供一个平台宿主使用。

Product 注册表拒绝模棱两可的 Product 标识，不选择默认 Product。 发现含有注册表； OEM 策略过滤器； Product 路由器从中选择。

### Product 路由器（Product Router）

平台或 OEM 机制选择注册的 Product 进行发出，请求，工作区或坚持会话。

在恢复一个会话时，持续 `product_id` 是权威，除非执行一个明确的迁移。 路由决不能静默地将一个 Product 的会话重新解释为另一个 Product。

### Session 身份信封（Session Identity Envelope）

一个小的通用，版本的路由头以原子方式被规范 Session 持久化负责方所犯。 它包含一个明确的 `product_id`，连续性和 Session 标识，并被限定为不透明 provider/locator 歧视者。 它包含无 Product 载荷，凭据，可变运行时状态，路径或信任决策。

AppHost 通过注入，修订版本绑定的 Session identity/catalog 端口在 Product 特有解析前消耗消息封装。 没有消息封装的旧版候选项需要明确的由 Product 负责的导入，并且从未被 AppHost 指定一个默认 Product。

### 宿主／呈现配置插件（Host/Presentation Profile Plugin）

规范清单支持的 Plugin 投稿，用于一个获准的交付表格，例如嵌入式 TUI，桌面应用程序，WebUI 或远程客户端。 Product 标识和交付配置为正交：CodingTUI 和 CodingApp 配置可能共用相同的 Coding Product 和范围 Product Runtime。

这不是另一种 Plugin 型，Product 注册表，AppHost 实例或运行时负责方。 现有 Product/OEM Plugin 准入拥有来源信任和代次生命周期； AppHost 只收到一个被接纳的不可变描述符和工厂。

### Product 运行时计划（Product Runtime Plan）

Product 负责，仅数据声明 of 运行时能力槽位，基线选择，允许超过来源和配置。

Product Runtime 计划不包含工厂，凭据，插件发现或活对象。

### 插件装配包（Plugin Composition Set）

Product 负责，只使用数据，Plugin 选择和默认命名空间配置的可重复使用列表，一个 Product Runtime 计划或 OEM 配置可以扩展。

Plugin 装配 Set 不是 Product 配置，OEM 配置，Runtime 配置，能力 Bundle，也不是实时的代次。 它不能包含可调用对象，凭据，挂载的提供方或决定权超过选择的 Product/OEM 上限。

Product - 自主选择器一次编译成一个具有 Plugin 来源信息的衍生 `ProductRuntimePlan` 的默认值； 它们不是作为外部 Product 层提供的。 OEM，Extension 和 Session 的选手保留其现有的获准的层路径，之后 `RuntimeProfileResolver` 运行一次。

### 已解析运行时配置（Resolved Runtime Profile）

将 Product、OEM、扩展和会话层适用于 Product Runtime 计划的确定性结果。

它的持久化快照解释了 Product Session 使用的是哪些能力执行和配置。

### Product 运行时（Product Runtime）

一个实时，一个 Product 的执行绑定一个特定的生命周期作用域。 它由来自解析 Runtime 配置的 Product 工厂创建，并被接纳为资源和服务。

Product Runtime 不是全球的单例。 进程或租户范围服务可以共享，但 Product，工作区，会话和通道状态遵循其申报的作用域。

### 活跃 Product（Active Product）

其运行时拥有当前 Product Session 的 Product 并解释当前输入，上下文，策略，交付物和呈现。

一个 Product Session 就有一个活动 Product。 平台或 OEM 可以同时宿主多个 Product 运行时和 Product 会话。

### Product 会话（Product Session）

由一个 Product 拥有并由该 Product 的会话模式和兼容性策略识别的持久化或 ephemer 交互作用域。

Product Session 记录其 `product_id` 和恢复叉，回放，诊断信息和迁移所需的运行时选择。 添加一个能力不是变更是自有的 Product 标识。

### Product 移交（Product Handoff）

Work 项，交付物引用或用户意图从一个 Product Session 明确转移到另一个 Product。

例如，Coding 可能创建甲板交付物，并交给 PPT Product Session 进行画布级编辑。 Product 移交不是来源会话's `product_id` 的在位变种。

### 具备代码能力的 Product（Code-Enabled Product）

挂载 Product 批准的 Product，与 Product 无关工作区，文件，进程，Sandbox，审批或自动化能力不采用 Coding Product 的领域标识或完整的仓库工程生命周期。

每个 Product 可能都是代码化的，但不是每个 Product 都是 Coding Product。 挂载由 Harness 负责的读取，列表，搜索，写入，编辑或进程执行机制不创建第二个 Product，变更活动 `product_id`或授权不受限制的 Shell，network，软件包 - Install 或工作区访问。 拥有的 Product 仍然选择了能力包，授权项，根目录，默认值，提示词措辞，交付物意义和呈现。

### Coding Product／代码产品

其内核拥有完整的仓库工程经验的 Product，包括 Coding 专用提示词，工具包装默认值，仓库和 Git 工作流程，会话兼容性，诊断信息和 Product 呈现。

Coding 提供 `coding.arch` 和 `coding.lsp` 通过 Product - 允许配置。 [Harness](../architecture/harness/current-owner-map.md) 计划，绑定，运行并预测能力图。 Workspace 读取，列表，搜索，写写，编辑和进程执行方面属于与 Product 无关 `harness.workspace` 能力，由 Coding 选择和配置； 它们不是 Coding——仅仅因为 Coding 是它们的第一个使用方而拥有的。 其他 Coding - 独家 Product Kernel 语义仍然为 Product 负责，即使它们没有被表示为可挂载的能力 IDs。

## OEM 模型

### OEM／OEM 配置

一个品牌或策略特有的平台配置，它选择产品，并覆盖其允许的配置，资源，能力，模型，权限，通道和呈现。

OEM 不是自动的 Product。 只有当它定义了独特的 Product 内尔并注册了自己的 Product 标识时，它才会成为 Product。

### OEM 包（OEM Package）

提供 OEM 描述符或 OEM 配置，可选 OEM CLI，资源叠加，扩展贡献，品牌和 Product 可用性策略的可安装发行。

一个 OEM 软件包可以启用并配置多个 Product 软件包。

### OEM 配置描述（OEM Profile）

只识别 OEM 启用的产品，默认 Product，Product 专用的叠加，共享扩展，品牌，模型策略和权限策略的数据的配置。

OEM 配置不得包含实时的运行时对象或凭据。

### OEM 层（OEM Layer）

被认可的 OEM-owned 选择或资源组合适用于 Product 已声明的超标点。

OEM 层不能改变 Product 密封的能力槽位，不能仅仅通过被发现而获得决定权。

### 多 Product OEM（Multi-Product OEM）

一个 OEM 配置接纳一个以上的 Product，例如 Coding 和 PPT 进入同一个平台宿主。

多 Product 表示共安装和 routable 产品。 这并不意味着一个 Product Session 同时拥有多个拥有的 Product 标识。

### OEM 自有 Product（OEM Product）

仅在 OEM 软件包定义和注册一个截然不同的 Product Kernel 和 Product 标识时才使用此术语。

不要使用 OEM Product 作为 OEM 软件包，OEM 配置的同义词，一个品牌的 Coding 发出或者一个带有 OEM 重叠的 Product。

## 能力装配

本节定义词汇。 绑定，冲突，依赖，决定权和生命周期规则由 [能力的变体选择与替换](../architecture/harness/capability-variation-and-replacement-boundary.md) 定义。 顶级依赖方向和挂载生命周期由 [能力依赖和挂载生命周期](../architecture/harness/capability-dependency-and-mount-lifecycle.md) 决策定义。

### 能力（Capability）

一个命名为运行时或领域的顾虑，如会话存储，内存提供商，压缩规划器，工具定义，命令描述符，甲板渲染器或交付物处理器。

### 能力标识（Capability ID）

稳定带负责方限定标识的顶级能力，如 `harness.workspace`，`harness.resources`，`harness.session`，`coding.lsp` 或 `coding.arch`。

一个能力标识命名了定义和依赖目标。 它不是一个实时的挂载，实现键，Python 协议，权限，工具名称或 Plugin 标识。 架构文档在 Product 为能力曝光挂载策略时，可能会调用它*可挂载*。

### 能力运行时组合（Capability Bundle）

负责方由运行时边界组成，完全执行一个能力标识。 它可能包含工具，资源，有类型的公共面视图以及更为详细的作用域，刷新，选择和诊断生命周期的私有绑定面。

一个顶级的挂载代次描述了公共的 Bundle 绑定。 私有 Facet 代次仍然是用于内部刷新的权威，一个 Bundle 可能持有明显的租约或稳定的引用到较宽寿命的 Facet。 它不能在其安全边界中捕捉寿命较短的具体价值。

能力套装不是 Product 能力套装。 前者在运行时执行一个能力标识； 后者是一个组装或分配组，可以交付若干个能力 Bundles，资源家族和能力 Packs。

### Harness 能力／共享能力（Harness Capability）

与 Product 无关能力，其公共契约，可重复使用的机制或明确可压倒性的平台默认为 Harness 所有。 例如授权进程发出，工作区操作，资源发现，审批协调，运行时配置解析以及共享生命周期机制。

`Harness Capability` 是规范面向负责方的术语。 `Shared capability` 可以描述其跨产品的再利用，但它不是 Plugin 清单类型或单独的激活对象。 共享并不意味着 Global 单例，对每 Product 强制使用或由每 Product 配置相同。 产品仍然拥有领域默认值，准入，激活，策略和呈现，除非特定的边界另有说法。

### Product 能力要求（Product Capability Requirement）

Skill，Method，Work 计划，Session 操作或 Product 默认所申报的不透明 Product 级请求，用于命名能力。 要求不命名可执行文件处理器，选择一个 Harness 实现，Grant 决定权或暗示激活。 主动 Product 通过被接纳的能力目录和策略解决。

### 能力依赖（Capability Dependency）

从一个能力标识到另一个的申报要求。 在架构关系图 `A -> B` 中表示 A 取决于 B。 依附的能力先绑定，最后处置。

依赖可能要求狭义的面视图，但该视图不会创建新的顶级节点或授予权限。 权限，配置值和注入的实现协议不是能力依赖。

### 绑定分面（Binding Facet）

负责方私有选择，提供商，贡献家族或生命周期单位在能力套装内。 `prompt.sections` 或 `interaction.side_question` 等 Runtime 配置槽位可以起到绑定 Facets 的作用，而不会成为顶级的能力 IDs。

一个绑定 Facet 可以保留焦点选择，刷新，快照和诊断语义。 其负责方向顶级关系图共投放能力状态。

### 能力槽（Capability Slot）

Product - 宣布的一个或数个执行能力可能约束的地点。 槽位定义了装配形状，生命周期作用域，刷新边界，并允许贡献来源。 当槽位暴露出可替换或可堆叠的行为，`variation_semantic` 分别记录总贡献，有序拦截或独占替换。

能力槽位不是自动的顶级能力依赖节点。 这可能是一个私家绑定 Facet 的粗体能力 Bundle。

### 运行时能力形态（Runtime Capability Shape）

`RuntimeCapabilitySlot` 声明的配置解析重要和标识规则：`single`，`exclusive`，`ordered` 或 `append_only`。 形状解答选择如何保留和绑定； 它与解析的提供商或扩展接口应用的行为变更语义是分开的。

`ordered` 形状可以提供聚合贡献或有序拦截。 一个 `single` 或 `exclusive` 形状可以提供一个提供商而不暗示每个来源都被允许替换。 `exclusive` 还需要一个密封的刷新边界。 `append_only` 保留了在拥有总量契约允许的情况下的重复选择。

### 能力提供者（Capability Provider）

一个工厂，适配器或实时的实现，可以在发现，准入和解析之后满足一个能力槽位。 提供商不仅仅通过安装或发现而获得决定权。

对于顶级的完整支架替换，能力负责方首先给予资格，然后在完全正常的候选项和有效授权项上执行最后准入。 Product 策略只从这些招生中挑选。 候选项指纹包括它的声明，配置，dependency/source/scope 和目标能力定义事实； 仅 Provider ID 和版本是不够的决定权或恢复标识。

### 能力组件（Capability Component）

有类型的贡献在由负责方定义的模式版本下，在现有的能力 Bundle 内部集合，例如 `coding.lsp` 内部的一个语言服务端路由或 `coding.arch` 内部的一个分析器。

准确的能力负责方定义了组件标识，冲突，顺序，方面，刷新和处置，然后发布一个负责方代次中被获准的集。 能力组件无法替换完整的 Bundle，发布一个关系图挂载或变更一个实时的 Bundle 注册表。

### 覆盖／变体（Override）

用于允许的 Product 或平台默认变更的伞形术语。 `Override` 没有定义冲突规则。 架构文档必须指定可应用的集合贡献、有序拦截、资源重叠或专属替换语义，而不是依赖未说明的最后写成的行为。

Runtime 能力形状和变体语义为正交形。 架构文档必须在运行时配置槽位绑定可替换或可堆叠的行为时同时使用记录。

### 聚合贡献（Aggregate Contribution）

一种装配语义，每一份被获准的贡献仍然活跃，拥有的 Product 或 Harness 机制在决定性上结合。 工具，命令，钩子和服务端定义目录当拥有的边界允许多个条目时，可以使用此语义。

### 有序拦截（Ordered Interception）

一种装配语义，其中接纳处理器形成明确有序的处理流程。 每个处理器代表前往，观察或者在宣布的错误策略下改变下一个结果。 排序是已解决的契约的一部分，不得依赖偶然的发现命令。

### 装饰（Decoration）

一种限制性的有序拦截形式，它包裹一个已经解决的能力而不取其选择中的职责归属。 追踪、度量衡和缓存是典型的装饰。 装饰者必须保留底部的决定权和生命周期契约，不能削弱不变量强制执行层。

### 独占替换（Exclusive Replacement）

一种装配语义学中，完全有一个被接纳的提供商在被宣布的变更接口中是活性的。 选择是明确且可解释的：拥有的接口可能定义确定性优先，要求一个命名为提供商或者拒绝候选项使其策略无法分解。 它不得依赖附带的最后写法或发现顺序。 配置绑定时，Runtime 能力形状独立管辖选择保留和刷新。 任意的回退由自有的 Product 或平台策略选择。

### 协议注入（Protocol Injection）

实现的装配根目录线通过稳定的协议或公用能力契约。 注入对象的 Runtime 调用不产生反向来源依赖：Harness 决不能产生导入或解释通过中性契约注入的 Product 实现。

### 组合根（Composition Root）

发现，承认，解析，构造，绑定，处置一个运行时对象关系图的外置生命周期负责方。 装配根可能知道多个层的具体执行； 组成层必须继续仅依靠其公共内部的契约。

### 不变量执行层（Invariant Enforcement Layer）

保存决定权，审批，沙箱，资源限值，校验或清理的不可通行包装器，围绕可替换的提供商或私有机制进行保证。 Product 和 Plugin 的变更可能收紧这些保证，但不能取代或削弱强制执行层。

### 可信后端替换（Trusted Backend Substitution）

用明确信任的平台装配点替换私有机制。 这不是普通的 Plugin 权利，只有在拥有边界的人故意发布这样的扩展接口时才存在。

### 能力包（Capability Pack）

运行时配置通过准入后，Product 为单个能力项族批准的一组有序贡献项。

在代码中，`CapabilityPack[T]` 包含一个 `pack_id`，来源，优先级，启用了状态，并排序了 `T` 项。 工具包和命令包就是例子。

能力包不是可安装的档案，Product 软件包，Plugin 或多类别绑定。 它没有发现贡献项或授权项决定权。

### Product 能力组合包（Product Capability Bundle）

由几个相关的能力和资源家族组成的组装或分布级组装，可以进入 Product。

例如，一个 `ppt-authoring` Product 能力套装可以提供技能，提示词碎片，工具和命令能力包，甲板资产，渲染器以及交付物处理器。 每个类别仍然通过自己的 Product——拥有的准入，信任，装配和生命周期规则。

Product 能力套装不会成为活动 Product。 如果需要 PPT-specific 画布状态，会话兼容性，压缩，审批或交付物生命周期，则使用 PPT Product 和一个明显的 Product 移交。

Product 能力 Bundle 不是顶级的能力 DAG 节点。 其内容独立输入其由负责方定义的能力套装，资源套装或能力包准入路径。

### 能力挂载（Capability Mount）

由 Product 负责的行为和产生的绑定，通过它，一个被获准的能力 Bundle 可以在特定的运行时作用域中使用。

`coding.lsp` 等能力标识将定义命名； 它本身并不是挂载。 具体挂载将能力标识与进程，承租人，工作区，Session，轮次或 Channel 作用域实例和实时的代次结合。

### 挂载策略（Mount Policy）

Product 策略，决定一个被接纳的能力何时挂载。 常见值为 `disabled`，`on_demand` 和 `always`。 挂载策略不选择提供商，Grant 决定权，也不识别一个实时的运行时实例。

### 已挂载能力（Mounted Capability）

其中一人承认能力绑定在运行时作用域具体上。 例如，`coding.lsp@session:session-42` 对于一个挂载的能力来说是一个有用的诊断标签，而 `coding.lsp` 仍然是它的能力标识。

范围 Product 默认值的挂载，手动选择，技能和 Method/Work 步骤是添加剂，独立拥有； 释放一个作用域绝不能删除另一个作用域的请求。 一个挂载的能力拥有其申报的依赖所要求的生命周期或导入。 它与 AppService 控制租约无关。

例如，Coding 可以在保持活动 Product 的同时激活 `ppt-authoring` Product 能力 Bundle。 其被允许的内装物可贡献资源和能力包或请求负责方定义能力挂载。 Product Session 应快照连续性临界挂载能力标识，兼容版本，并单独激活绑定来源信息。

## 软件包、插件、扩展与资源模型

### 包（需加限定词）（Package）

一个在架构文档中必须限定的超载的实现单词。

使用 Product 软件包进行可安装的 Product，OEM 软件包进行可安装的 OEM 配置，使用资源软件包进行可安装的资源集合。 只对 Python import/distribution 概念使用 Python 软件包； 这并不意味着 Loushang 资源软件包、Plugin 或 Product 软件包。 当职责归属重要时，不要使用不符合条件的软件包。

### 资源包（Resource Package）

可安装或可实现的资源集合，如技能，提示词，主题，扩展和 Product——特定资产。

一个资源软件包为一个被接纳的 Product 贡献内容。 它不注册或启动 Product，除非它也执行单独的 Product 软件包注册契约。

### 插件（Plugin）

一个可独立选择的激活标识，将一个或一个以上的有类型的贡献声明及其管理来源信息分组。 Plugin 可携带资源，工具或命令包，能力提供方，扩展或未来的由负责方定义的缴款种类。 它与它的软件包字节，资源根目录，执行进程或任何贡献的能力不是同义词。

Product 和 OEM 激活和信任策略下的一个 Plugin 运行。 它并不拥有 Product 生命周期，选择主动 Product 或者仅仅通过安装来获取执行权限。 Plugin 是清单后置的标识和激活边界，而不是安装的字节或实现的目录本身。

仅在需要独立选择，更新，撤销，trust/execution 决策或原子贡献分组时创建 Plugin 标识。 原生技能和其他直接发现的资源不需要合成 Plugin 标识。 Product 嵌入式贡献项同样仍然是 Product Building 输入，除非 Product 有意暴露独立 Plugin 生命周期。

清单解析为惰性。 如果一个 Plugin 有一个可执行文件声明入口，Product/OEM 的赋能，来源信任，不可变内容标识，作用域，与安全相关的配置和执行审批在入口导入或发出之前被决定。 最后贡献准入仍然属于准确的能力，Extension，资源，Agent，事件或者其他负责方。

### Plugin 管理服务（Plugin Management Service）

Plugin 安装的唯一 Product - 扫描协调器，启用，更新，修复，删除以及最后的数据删除。 每 CLI，RPC，UI，SDK，ACP 或 JSON-RPC 适配器提交相同的有类型的，幂等的，修订版本检查命令，并观察其持久化操作状态。

服务坐标为软件包，配置，选择，准确的负责方事务，但不取代它们的剖面，准入，发布，停用或投影决定权。

### Agent 定义（Agent Definition）

仅用于描述一个 Agent 角色和引用的 Product 数据贡献，用于录入的提示词，模型策略，Tool/Skill 选择器，内存策略，隔离策略以及可选的命名为 Plugin 装配 Set。

Agent 定义在发现，声明或绑定期间不创建 Agent。 Product Agent 宿主承认它或者加入父级 Product Session 装配或者在请求不同的装配时创建一个明确的子项 Product Session。

它可能可以被引用可选接纳提示词，model/effort 请求，Tool/Skill/MCP 选择器，更严格的 permission/isolation 模式，内存方面，背景策略和限制，但不能扩大 Product 的上限。 钩子仍然是 Event/Extension 贡献，初始用户提示词属于创建子进程请求，并承诺 Model 输入而不是可重复使用的 Agent 定义。

### 扩展（Extension）

可执行文件或声明式可选行为通过定义的扩展接口贡献，如工具，命令，钩子，策略截击器，审批替换，渲染器或通道适配器。

Extension 是 Plugin 或资源软件包携带的一种可能的贡献。 Product 或 OEM 策略决定它是否被接纳和活跃。 Extension 不能仅仅因为描述符被发现而成为 Product 或获得执行权限。

规范关系是：

```text
source authority -> immutable package artifact -> Plugin manifest
                 -> typed declarations -> exact Capability/Resource/Tool/
                                          Command/Extension owners
```

并不是每个资源软件包都是一个 Plugin：一个配置的包根目录可以直接消耗。 并不是每个 Plugin 都携带一个资源或 Extension：它可能只提供一个能力提供方或工具包。 不是每个 Extension 都需要一个专用的软件包：内置的 Product 装配可能会贡献一个没有独立 Plugin 标识。

### 技能／Skill

教模型专业工作流程的资源指令，领域常规或工具-usage 模式。

Skill 是 Product 内容或可选贡献。 它不是可执行文件决定权，Product，也不是工具或 Extension 的替换。

### Product 素材／产品素材（Product Asset）

Product - 被解释的文件用于创建或呈现领域交付物，例如甲板模板，幻灯片布局，品牌套件，图像，文档模板或设计资产。

Harness 可能作为资源发现和跟踪该资产，而 Product 拥有其语义类型，校验，预览，激活和交付物行为。

### Deck 素材／演示文稿素材（Deck Asset）

一个 PPT-domain Product 资产，如呈现模板，幻灯片布局，主机，主题，品牌包或可重复使用的媒体项目。

甲板资产可随 PPT Product，OEM 套装或 Product 能力套装一起装运。 它不是一个 Skill，不应仅作为一个模式来重新使用相对的文件系统路径。

## 规范启动方式的含义

### 中立平台启动（Neutral Platform Launch）

```text
loushang
  -> resolve Default OEM
  -> resolve that OEM's Default Product
  -> create the selected Product Runtime
```

### 使用 OEM 品牌启动（OEM-Branded Launch）

```text
acme
  -> start the shared Platform Host with OEM Profile "acme"
  -> select Product "coding"
  -> activate admitted OEM and ppt-authoring bundle contributions
```

在这个例子中，`coding` 仍然是活跃的 Product。 OEM 配置和激实时的 Product 能力 Bundle 来源信息以及由此而来的挂载的能力标识分别录制。

### 完整启动 PPT 产品或移交（Full PPT Launch Or Handoff）

```text
loushang ppt
  -> select Product "ppt"
  -> create a PPT Product Session
```

当 PPT 拥有会话，帆布，甲板生命周期，压缩，策略或呈现语义时使用这个路径。

## 关系规则

- Harness 提供机制； 产品提供领域默认值和语义。
- Product 软件包注册了 Product； Plugin 为 Product 贡献项。
- OEM 软件包可能配置多个 Product 软件包。
- 一个平台宿主可以同时运行多个产品。
- 一个 Product Session 就有一个活动 Product。
- Product 可激活许多被接纳的能力包装和 Product 能力套装； 只有由负责方定义的能力 IDs 生产挂载的能力。
- Product 能力套装可增强 Product； 它不会静默地取代它。
- Product 移交的交叉明确为 Product 会话边界。
- 安装，发现，准入，激活和执行是独立的生命周期决策。

## 应避免使用的术语

### Product Plugin

避免这个名词，因为它将 Product 注册与可选的 Plugin 贡献合起来。 使用 Product 软件包，除非主题具体执行契约两者，并明确命名这两个角色。

### PPT Skill 包（PPT Skill Pack）

当软件包还包含工具，命令，渲染器或甲板资产时，避免这一术语。 使用 `ppt-authoring` Product 能力套装。 仅对包含技能的集合使用 Skill 包。

### OEM 自有 Product（OEM Product）

避免此名词用于品牌的启动器或 Product 叠加。 酌情使用 OEM CLI，OEM 配置，OEM 软件包或用 OEM 层的 Product。

### 多产品 Session（Multi-Product Session）

避免这个术语。 使用多产 OEM 进行部署可用性，Product 移交的交叉产电转移或者如果一个真正新的 Product Kernel 拥有统一的会话，则使用编组 Product。

### `loushang.<OEM>.cli`

将此视为可能的 Python 模块路径，而不是架构概念或所要求的包装约定。 规范的概念是 OEM CLI，OEM Descriptor/Profile，注册发出入口和共享平台宿主。

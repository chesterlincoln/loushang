# 统一插件架构 V2

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/architecture.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/architecture.md)（机器辅助翻译）

## 决策概要

Loushang 应该有一个 Plugin 体验，而不是一个通用 Plugin 对象。

Plugin 是可独立选择的激活标识，它分组有类型的贡献及其管理来源信息。它不是 Product Kernel，一个能力，一个 Skill，一个工具，一个进程，一个软件包，一个 Extension，一个服务定位器或者它所携带的一切的负责方。

架构只统一了变更的真正原因之一：

- 一个软件包和来源权限模型；
- 一个惰性清单和声明模型；
- - 一个理想的状态命令决定权；
- 一种决心，预检，选择，承认，绑定，投影和退休的脊椎；
- 小型作者投影，而不是这些契约；与
- 一个相关解释视图而不是独立负责方状态。

Runtime 行为与凝聚的领域负责方。能力负责方承认并绑定提供方，资源负责方承认和项目资源，工具负责方发布工具，审批拥有决策，Sandbox 拥有封装，进程宿主拥有子项进程机制，Product 拥有装配。Plugin 层坐标；它不会吸收这些权限。

目标脊椎是：

```text
source authority evidence + bounded byte stream
  -> package lifecycle/store owner
  -> immutable package revision
  -> inert resolved Plugin descriptor
  -> pure preflight and versioned declarations
  -> Product selection and exact-owner admission
  -> execution authorization, when code is required
  -> exact-owner binding and generation publication
  -> read-only effective state and Plugin inventory
  -> drain, owner retirement, cleanup, and eventual GC
```

## 基本原则

### 1. 仅独立激活的组件具有 Plugin 标识

内容不能仅仅因为可以发现、包装或可执行而变成 Plugin。仅在至少需要其中之一时创建 Plugin 标识：

- 独立启用、禁用、更新或删除；
- 独立版本和依赖解析；
- 明确信任或执行决策；
- 几项贡献项中的原子选择项；或
- 可单独解释的生命周期和来源信息。

原生 `SKILL.md`，提示词，主题或资产通常仍为资源。Product 嵌入式的静态贡献通常仍为 Product building 输入。如果同一贡献必须独立启用、更新或撤销，则可以将其包装为 Plugin 而不改变其下游负责方契约。

### 2. 先提供静态描述，再执行行为

发现，检查，依赖解析，配置校验和选择在惰性，有界，可序列的数据上运行。它们不使用导入模块，运行 a 脚本，启动一个 Worker，联系一个未申报的服务或者变更一个运行时注册表。

执行开始于一个精确的不可变修订版本，声明来源，配置，作用域，请求的决定权，策略快照和审批的使用被加入并重新验证后。

### 3. 权限通过限定接口注入，禁止自行声明

清单可能为请求决定权。它不能授予决定权，标记自己信任，选择自己的 Sandbox 豁免，发布到另一个负责方的代次或扩展 Product 策略。来源位置，签名，发布方，安装作用域和信任是由宿主负责的策略评价的独立事实。

### 4. 每项变更和注册都具有唯一确定的负责方

定义不变量的负责方承认，发布，排水，修理，并退役该不变量保护的状态。Plugin 管理层可能持有引用和汇总状态，但不能成为第二个注册，能力，资源，工具，外部领域或清理负责方。

### 5. 显式声明操作是否可逆

Live 注册和负责方代次必须拥有幂等的停用句柄。进程启动有终止和清理。软件包更新阶段在指针切换之前是新的修订版本。不可逆的外部效应从来不被称为"可回滚"，仅仅因为其调用方是 Plugin。

Loushang 没有强制推行通用的 Terraform-风格的 `plan/apply` 协议。普通脚本和工具使用现有的副作用，策略，审批，Sandbox 和审计路径。带有持久化外部变更的领域可以在准确的负责方下定义自己的有类型的 prepare/apply/reconcile 契约；这是领域能力，不是 Plugin 生命周期。

### 6. 通过投影简化开发体验，复用同一运行时

SDK 可能向普通作者隐藏指纹，租约，审批回执，进程启动，IPC 和清理。它通过将小声明编译成相同的严格内部 IR 和精确负责方生命周期来完成这项工作。它不得添加环境 `PluginContext`，可变服务袋，直接注册表访问或特殊的内置绕行。

## 词汇和标识

| 概念 | 含义 | 可以执行代码吗？| Runtime 权限 |
| --- | --- | --- | --- |
| 资源 | Model - 或用户显示的内容如 Skill，提示词，方法，主题或资产 | 否；引用的动作是单独的 | 资源负责方 |
| 软件包交付物 | 不可变分布字节和依赖元数据 | 否 | 软件包存储仅 |
| Plugin | 可独立选择的激活标识 + 有类型的贡献项 | 不单靠标识 | 管理来源信息仅 |
| 贡献项 | 一个有类型的声明给一个负责方 | 取决于执行形状 | 候选项仅 |
| 能力 | 稳定类型化定义/Provider/使用方契约 | Provider 实现可选择 | 能力负责方与关系图 |
| Extension | Extension 负责方下的 Product 可编程贡献 | 5月 (中文(简体) ) | Extension 负责方 |
| 内置 Plugin | Product - 装有明确 Plugin 标识的 Plugin | 在宣布的形状下 | 同样的下游负责方 |
| 嵌入式贡献项 | Product 构造输入不包含独立 Plugin 生命周期 | 只有当 Product 明确绑定信任的代码时 | Product 和下游负责方 |
| Worker | 监督子进程执行一个版本的负责方协议 | 是 | 授权范围超出 IPC 和封禁范围 |
| Plugin 实例修订版本 | 一个选中的 Plugin 修订版本，配置，作用域和执行域 | 坐标为直径宿主 | 实例生命周期与来源信息仅 |
| 负责方代次 | 能力，资源，工具，Extension 或其他负责方状态准确发布 | 负责方定义 | 精确负责方 |

### 相互独立的声明维度

清单和声明模型保存着这些决策独立。Product 策略可能约束有效的组合，但不能从另一个中推断出轴：

| 轴 | 问题 | 示例 |
| --- | --- | --- |
| 交付物 | 不可变字节的分布如何？| 嵌入式字节，已校验的目录，轮，绑定的注册表或 Git 交付物 |
| Plugin 标识 | 哪些是独立安装、选择、更新或撤销的？| `harness.stats.default` |
| 贡献项 | 给负责方什么？| `resource_item`、 `tool_pack`、 `command_pack`、 `capability_provider`、 `continuity_provider` |
| 能力 | 哪些稳定的 Product 契约得到实施？| `harness.stats`、 `coding.lsp` |
| 执行地形学 | 实现运行号在哪？| 无，进程内，一发本地进程，长期存在本地 Worker，远程服务 |
| 信任与权限 | 这究竟有什么用？| 宿主等同，工作区读取，限制网络，外部变更 |
| 生命周期 | 执行的活体保存了多久？| 调用、Session、Product 运行时、部署 |
| 安置和作用域级 | 其选择和效力在哪里？| Product 嵌入式，项目，用户，租户，部署 |

因此，`resource`、`capability`、`worker` 和 `remote` 不是 Plugin 类型。单 Plugin 标识和能力契约可以保留其公用标识，而后修订版本变更则从进程内实现到包含的本地 Worker。变更仍需要一个新的不可变修订版本，新鲜的准入和兼容性证据；它不需要第二个 Plugin 架构。

执行地形学，生命周期和最小决定权通常与准确的贡献和可执行文件使用结合，而不是与 Plugin 整体结合。软件包可以携带只使用数据的 Skill 和本地的 Worker，而不授予 Skill 的 Worker 的生命周期或决定权。

发布方资格是有类型的标识加盟，并不一定是 DNS-style 显示字符串。例如，当前内置的 ID `coding.lsp.default`，由 Loushang 的内置 source/publisher 决定权及其不可变软件包修订版本来限定。外部发布必须提供同样明确的发布方决定权；单显示名称从不标识。

标识域不能崩溃：

```text
artifact identity      = source authority + immutable content digest
Plugin identity        = publisher-qualified Plugin ID
Plugin revision        = Plugin identity + artifact identity + engine contract
installation identity  = Plugin revision + installation scope
Instance identity      = installation + Product + runtime scope + configuration
contribution identity  = Plugin revision + declaration kind + owner-qualified ID
owner generation       = owner ID + runtime scope + monotonic generation
execution use          = exact subject + one decision + one attempt
```

人类可读的名字是标签，而不是加入。每个交叉层加盟使用精确有类型的标识和指纹。

当前的 `RuntimeCapabilityScope` 词汇仍为 `process`，`tenant`，`workspace`，`session`，`turn` 和 `channel`。Plugin 生命周期没有引入环境 `agent` 作用域：一个 Agent 在 Session/Product 装配中持有一个明确的成员关系租约。一个租约属于一个作用域，准确的负责方代次；根目录 Plugin 对象不能捕捉外国租约。

## 职责模型

### 固定控制面

以下内容不能仅仅因为软件包调用本身就是 Plugin 而被替换：

- Product 内核和 Agent 循环语义；
- Runtime 配置和 Product 装配；
- 能力图规划、绑定和投影；
- 策略、审批、授权和 Sandbox 强制执行；
- 软件包修订版本核查和预期状态日志；
- 负责方准入、发布、停用和修理；与
- 规范审计，Model 输入持久化以及有效的状态时钟。

Agent 循环型特别保留为 `loushang.agent` 型拥有。插件可在循环周围贡献有类型的工具，资源，能力提供方和呈现或协议适配器；它们不会取代它的状态机。

### 类型化扩展接口

每个可插件的机制有三个凝聚部分：

1. (a) 领域拥有的稳定定义；
2. (a) 负责方获准的一个或多个 Provider 候选项；与
3. 从精确挂载的代次中捕获的窄使用方面。

多提供商聚合是负责方定义。Plugin 管理器不能发明合并，优先，替换或冲突规则。资源目录可以聚合许多来源组件，因为资源负责方定义了策略；完整的能力套装仍为一个负责方接收的 Provider。

### 单一写入方与多个投影

| 状态 | 单曲写入方 | 读取投影 |
| --- | --- | --- |
| 软件包修订版本与租约 | 软件包生命周期/存储负责方 | Plugin 库存，诊断信息 |
| Plugin 理想状态 | `PluginManagementService` | CLI/RPC/UI/SDK |
| 执行决策及其用途 | Approval/execution 信任负责方 | 审计、实例诊断信息 |
| 能力准入与挂载 | 准确的能力负责方和关系图绑定器 | 有效运行时数据 |
| 资源/工具/Extension 代次 | 精确领域负责方 | Product 使用方、状态 |
| 子进程 | 进程宿主绑定核定数 | 领域宿主诊断信息 |
| Sandbox 作用域 | 沙箱运行时 | 执行状态 |
| 对 Model 可见输入 | Session/model 调用持久化负责方 | 回放与审计 |

盘点是只读连结到这些来源。它永远不会成为第二个与负责方分类账有分歧的缓存。

准确执行的决定权名称仍然刻意：`RuntimeProfileResolver` 解决了配置的选择，`ProductCapabilityProviderResolver` 在负责方获准的完整提供方中选择，`RuntimeCapabilityGraphBinder` 单独发布能力图，`RuntimeCapabilityGraphProjector` 单独预测其有效的状态。`RegistrationScope` 及其负责方——合格租约保留注册保管责任。没有新的 Plugin 配置解析器，Global Plugin 事务或第五有效运行时时钟。

## 交付物、清单与声明模型

### 安全获取与物化

来源决定权认证来源，获取字节，并通过软件包 lifecycle/store 负责方拥有的限定 sink/port 来释放来源信息。它不能选择隔离路径，提取或公布修订版本，绑定运行时或者绕过最终验证。软件包 lifecycle/store 负责方单曲管束隔离，提取，依赖验证，规范树消化，租约以及一棵不可变软件包树的原子发布。解析器，清单 parser，来源适配器或运行时负责方均不能消费部分下载或部分提取的树。

物化是失败时拒绝操作，必须：

- 执行配置的下载大小，扩展总字节数，文件计数，每文件大小，目录深度以及耗尽前的压缩-ratio 限制；
- 拒绝绝对路径，`..` 转录，duplicate/case - 缩合条目，设备文件，FIFOs，套接字以及可以逃出或别名于候选项树外的连锁或硬链接；
- 仅使用不跟随文件的创建，在宿主 - mind 隔离目录内写入，而从未对已公布的修订版本进行提取；
- 在获取、拆卸或验证时，执行无软件包管理器生命周期钩子、来源构建、设置脚本、导入或相邻的可执行文件；
- 解决每对不可变交付物的依赖，并附有预期摘要，递归适用相同的物化规则，并在激活前冻结完全的依赖关闭；与
- 计算规范 tree/release 摘要和依赖锁，重新验证最终树，然后在解剖上发布不可变修订版本或删除失败上的隔离。

声明评价或激活期间禁止动态依赖解析，下载，构建或安装。当前的 PyPI 物化器可以不使用轮子或包含的构造服务而引用 `uv pip install`/`pip install`；这是一个明显的当前安全漏洞，在 PLC9 关卡关闭前不能用于未信任的可执行文件 Plugin 准入。

### 一个规范运行时清单

一个独立可选的 Plugin 软件包有一个严格的 `plugin.json`。目标关闭的模式拒绝未知的键，重复的 JSON 键，无效的定位器，逃避共鸣，不支持的引擎版本，可变的根目录和不完整的贡献指数。当前解析器已经提供了严格 JSON，locator/root 检查，摘要证据和惰性解析；完成关闭的清单模式和引擎字段仍然是版本的交付变更。剖析器生成惰性 `ResolvedPluginPackage`；使用方不重新打开或重放清单。

运行时清单只包含有边框的数据：

- Plugin 标识，版本，引擎范围，并显示元数据；
- 完整的缴款指数和声明来源引用；
- 配置模式和默认值；
- 依赖和兼容性要求；
- 要求的 authority/effect 类和执行地形；与
- 接口元数据在激活之前需要检查。

ergoomic YAML，TOML，装饰器或 Python 构建器可能仅作为离线作者输入存在。包装将它决定性地编译为规范 JSON 和声明 IR。Python 构建器是明示的作者输入的构建步骤，绝不通过安装，验证，检查或运行时发现导入代码；其输出仍然不可信，并且通过同样的模式检查。宿主只消耗规范形式。

原生资源根目录仍然是清单无关的。当前解析器在 `plugin.json` 缺席时生成一个兼容性描述符的能力不得用于合成一个管理好的 Plugin 实例，用于平原资源根目录；资源目录切换必须明确这一区别。

### 统一的版本化、带标签的声明中间表示

每一笔贡献项都有一种歧视，模式版本、负责方、执行模型、配置引用和来源证据。目前实施的种类是 `resource_item`、`tool_pack`、`command_pack`、`capability_provider` 和负责方范围 `continuity_provider`；目前执行的执行模型是 `data_only`，经过核实的 `in_process`以及添加剂的内部 `local_worker` 声明地形。PLC9C1--C4 提供了默认不启用负责方仅限 protocol/supervisor 和只读能力适配器发出。PLC9C5 C5.4/C5.5c 后来只收录了明显的 Linux/Windows AMD64 Coding Product 金丝雀；省略策略仍然选择 Current。显式 Product 路由现在承认这些平台上独立作者，自成一体的只读查询轮。`continuity_provider` 不是一个通用组件 SDK：它的负责方完全是 `harness.continuity`，它进入私有进程连续性代次而不是一个 Runtime 配置槽位或 Session 关系图。

新的贡献或执行地形类型需要版本编解码器，明确兼容性诊断信息，负责方准入，生命周期测试以及回滚或停用证据。拒绝未知的版本；无通用 `dict[str, Any]` 回退达到运行时负责方。

声明是不可变提案。它们不含活天体闭合，服务引用，敏感信息或注册句柄。一个值得信任的作者定义可以构建声明，但其评价本身是准确的经批准的执行使用，无法激活。

### 与权限绑定的定位器

软件包路径成为不透明，决定权解析之后的合格定位器。这些问题只能通过已经核实的修订版本根目录来解决。下游负责方在实际可行的情况下接收内容句柄或边框读取器而不是环境文件系统路径。定位器从不暗示信任或权限。

## 生命周期和线化

没有 Plugin 状态机单曲。4个相关的状态家族仍为独立，与标识有关联：

```text
artifact/cache: Package lifecycle-owned quarantine, retention, and GC states
desired set:   {absent, installed_disabled, installed_enabled}
Instance:      ACTIVE --graceful--> DRAINING --> RETIRED
               ACTIVE --security--> REVOKING --> RETIRED
               DRAINING --security--> REVOKING
owner state:   exact domain-owner generation lifecycle
```

更新创建一个新的交付物和实例修订版本。它从不变更旧的修订版本的字节或实时的对象在原位。`update_staged` 是管理操作日志的进展，而期望的选择保持不变；这不是一个期望状态。准备同样属于激活或负责方操作，而不是 Plugin 实例执行状态机。

### 解析与检查

1. 来源决定权认证来源，并通过软件包 lifecycle/store 负责方的槽发送来源信息+一个边框字节流。
2. 软件包 lifecycle/store 负责方隔离并实现字节，然后在原子修订版本发布前绑定内容摘要，来源来源信息，依赖闭合和不可变根目录证据。嵌入式字节横跨同一个最终 verification/publication 边界。
3. 规范解析器返回一个惰性的描述符和有类型的定位器。
4. 检查可以报告每一个请求的贡献和决定权，而不装入可执行文件代码。

### 预检并声明

1. Product 选择修正作用域，配置，Plugin 修订版本和策略上限。
2. 只有数据声明文档在严格的模式下解码。
3. 可执行文件声明来源重新验证 source/publisher 来源信息，依赖闭合，撤销以及地形学资格，然后再消耗新鲜的精确审批决定和单用途保留。审批可以在宿主策略上限内允许动作；它永远不能授予宿主等同的信任或者将第三方代码转换为进程内候选项。
4. 评价只返回不可变声明；失败或取消在不发布状态的情况下消耗或中止尝试。
5. 所有声明来源在预检一次敲定前加入。

### 准入与绑定

1. Product 将装配集扩展为明确的 Plugin 选择；Plugin 无法自行选择。
2. 每个负责方精确的规范化，检查兼容性和冲突，并为其完整的候选项发布准入记录。
3. Product 在不扩大授权项的情况下解决负责方获得 Provider 闭合。
4. 宿主组件编写准确的负责方代次。
5. 发布是原子，只在现有的负责方事务内。没有交叉负责方假装事务。
6. Session 只有在完成所需的负责方代次和使用方捕获后才能使用。

### 禁用、撤销、更新和删除

- 为新装配禁用变更所期望的选择，排水管活实例租约，然后请求精确负责方停用。
- 安全立即取消新的使用区块，并使用较强的负责方 drain/termination 路径；在代码或注册仍在运行时，它不报告为完整。
- 更新阶段并在原子想要的指针切换之前验证新的修订版本。现有的会话要么保留其被钉的修订版本，要么得到明确的 `restart_required` 结果。
- 消除期望的顾虑安装状态。负责方停用，进程终止，私自数据删除，交付物 GC 和备份到期是独立的可观测操作。
- 清理可重试并刊载。失败从不报告假终态。

## 贡献项与 Skill 模型

### 资源与技能

技能是有类型的资源投影，而不是通用的插件。Skill 通常包含指令，元数据，引用，资产以及可选的命名脚本。资源目录及其 source/parser 机制本身可能是由负责方定义的 Plugin 组件；每一个发现的 Skill 仍为 `resource_item`，与资源标识和来源信息并存。

所有 Skill 列表，enable/disable，摘要，明确载荷，刷新和对模型可见路径必须汇合到一个资源目录代次上。目录的负载为正文懒散，绑定的读数精确为来源代次证据。原生工作区或用户技能不需要清单，安装记录，Plugin 实例或 Python SDK。

### 技能有脚本

脚本被支持内容，但是它们的存在没有给予执行权限。Skill 机体可以参考人文或模型指导的脚本。一个脚本成为管理的可执行文件动作，只能通过一个单独的严格的声明来绑定：

- 精确的资源或软件包修订版本和脚本摘要；
- interpreter/runtime，结构为无需 Shell 的 argv 模板，cwd 策略，并有环境的界限；
- 申报的投入、产出、超时、资源限制和副作用类；
- 要求的封装和 network/filesystem 上限；与
- 准确的 Tool/Policy/Approval/audit 职责归属。

目录和 Skill parser 从未执行脚本。PLC8 发布稳定 native/package 管理的 Skill 动作声明，并绑定执行精确资源负责方证据，审批，进程宿主，并需要封存。目前获准管理的执行路径是 Linux -- -- 具体的；其他脚本仍然只能通过已经授权的通用工具来引用。单是子进程就不是 Sandbox 了。

## 执行架构

执行地貌沿循生命周期，依赖，协议，纬度，部署以及封隔需求。信任和决定权仍然是单独的输入。选择不遵循“破坏性 Plugin”等粗糙标签。

| 地形学 | 适当使用 | 安全状况 | 负责方路径 | 状态 |
| --- | --- | --- | --- | --- |
| `none` | 资源与静态声明 | 无代码执行 | 有类型的解析器和精确负责方 | 作为 `data_only` 执行 |
| `in_process` | 窄低纬度第一 - party/OEM 提供方 | 单独确定的宿主等值信任；进程无法封存 | 已验证的定义评估器和组件宿主 | 部分执行 |
| `one_shot` | 受约束的脚本、格式化器、生成器、命令辅助函数 | 精确动作授权; 未信任的代码需要封存 | Exec/Tool 路径核定数 | PLC8 native/package 管理下的 Skill 外观接口已执行；目前在 Linux 上的执行管理 |
| `local_worker` | 长期存在，有状态，流式输出，原生，依赖冲突或第三方提供方 | 每个非宿主等效可执行文件都需要经过证明的不可降低的容器加窄 IPC | 准确的负责方宿主超过授权的进程宿主 | 声明，生命周期，监督，恢复和通过 PLC9C5 C5.5c 执行的明确的 Linux/Windows AMD64 Coding 金丝雀；独立作者的自装只读查询轮在这些平台上有明确的 Product 路由；默认仍为 Current |
| `remote_service` | 管理连接器或外部托管提供方 | 经认证的窄协议，外形策略，租户隔离和远程信任证据 | 准确的领域负责方对一个由宿主负责的客户端绑定 | Target; 协议特定 |

### Worker 模型监督

Loushang 应支持类似游牧的本地 Worker 形状，而不采用通用 Plugin 运行时协议。Worker 由非拥有的协调器开始，监测，健康检查，排水，终止，回收，而领域组件主机则保留准入，语义协议，状态和出版的职责归属。

常见的 Worker 消息封装可能只标准化机制：

- 版本和功能谈判；
- 不可变实例和尝试标识；
- 框框传输和背压；
- 就绪状态，心跳，取消，排水和终止；
- 审计关联和敏感信息句柄修改；与
- 崩溃，重新启动预算和清理证据。

握手和每个帧绑定准确的 Plugin 修订版本，实例，负责方代次，执行尝试，连接非 ce，方向和请求标识。过期代次，回放 IDs，错误方向帧，未知需要功能和交叉尝试响应失败时拒绝操作。环境和继承的文件描述符的发出被默认拒绝，并简化为明确的宿主建造的允许列表。

领域消息仍为负责方协议版本。远程服务使用相同的职责规则，但具有明显的标识，认证，可用性，撤销和数据剩余证据；它从不被当作带有 URL 的本地 Worker 处理。没有 Worker 或远程服务接收到远程 `PluginContext`，任意服务查找，生宿主注册表，可重用审批令牌或环境凭据。Worker 坠机只退役或降解依赖于它的确切的负责方代次。

激活授权只允许准确的创建子进程和握手。它不是未来 Worker 请求的无记名授权项。对于每个涉及文件系统，网络，凭据，进程的 IPC 请求，发布或外部效应，Host/domain 适配器重建一个规范精确的动作，并在需要时通过当前策略，审批，授权，Sandbox 和审计执行。Worker 只接收结果或狭长的操作句柄；它不能直接行使宿主决定权。纯计算消息可能包含在负责方协议中，但从不走私未申报的副作用。

### 进程隔离并非安全隔离

同一用户的子进程可能读作文件，继承环境变量，开放网络连接，启动后代，并检查同级模块进程。因此，Worker 路径要求现有的分离：

```text
Policy:    may this actor attempt the action?
Approval:  may this exact exception be granted once?
Sandbox:   what can the process actually access?
Host:      who owns start, I/O limits, termination, and cleanup?
Domain:    what do messages mean and what may be published?
```

创建子进程前需要的封装失败时拒绝操作。对于非宿主等同的本地代码，是普通 Product 策略不能降级的准入不变量。最佳降解是显而易见的，只能满足明确符合条件的宿主等值或非可执行文件路径；它从来没有满足所需的遏制。

## 安全模型

### 独立安全轴

宿主独立评价这些：

- 来源决定权和购置通道；
- 不可变交付物标识和释放来源信息；
- 发布方信任和宿主----同等资格；
- 安装和运行时作用域；
- 声明型和执行型地形；
- 请求文件系统、网络、进程、凭据和外部效应；
- Product/managed 策略上限；与
- 实际值 Sandbox 后端强制执行。

没有单独的 `trusted: true`，来源类型，签名，内置旗帜或进程边界替代其他的。

### 强制性不变量

1. 安装，检查，列出，验证，干编译不执行软件包代码。来源架构和软件包管理器生命周期钩子不包括在运行时安装中；以后承认它们需要单独的包含的构件服务和一个经过验证的输出交付物。
2. 未启用安装；不允许启用；被接纳者未挂载；无法为每个未来的动作安装。
3. 每个可执行文件使用重验证准确的修订版本，主题，执行主体，作用域，策略，决策生命周期，撤销时代以及封装要求。
4. 审批决策是不可变，在指定的情况下一次性使用，从未以无记名能力的身份传递到 Plugin 代码。
5. 敏感信息由宿主负责的句柄在最窄的调用边界解决。清单，日志，状态，模型输入，Worker 帧和审批文本不包含可重复使用的敏感信息值。
6. 对 Model 可见的 Plugin 和 Skill 内容在采样前分别使用准确的来源信息，来源修订版本，摘要优先和选择事实。
7. 软件包定位器在解析之后无法逃脱经过验证的根目录或变更。
8. 未知的模式，贡献类型，执行形状，权限和 IPC 消息失败时拒绝操作。
9. 终止、停用、清理和数据删除有不同的回执；一种不能从另一个推断出来。
10. 库存和诊断信息均为投影，不能激活，授权或修复状态通过读作路径。

### 威胁模型

设计假设插件及其依赖可能是恶意的，buggy，过期在发布之后失密或者故意误导。它还假设配置可能同时被更改，而宿主可能在任意一个生命周期边界坠毁。该系统必须包含或诊断：

- 导入在发现上安装钩子执行；
- check/time-使用攻击的可变包时间；
- 路径逆向和共联脱逃；
- 依赖替换和修订版本漂移；
- 决定权通货膨胀和审批回放；
- 伪造就绪状态、过期 IPC 响应和 Worker 协议混淆；
- 输出洪泛、进程炸弹、挂起和取消竞态；
- 泄漏的敏感信息或环境值；
- 部分更新，停用，清理，并崩溃恢复；与
- 相冲突或过期负责方出版物。

## 开发者经验与公共 SDK

公众经验是故意分层的。作者使用符合要求的最低水平。

| 职等 | 开发者输入 | Plugin 标识? | 执行 | 稳定目标 |
| --- | --- | --- | --- | --- |
| L0 原生资源 | 常规 `SKILL.md`，提示词，主题，方法，资产 | 否 | 声明式; 可选管理的动作使用单独的严格声明 | 无需 SDK |
| L1 数据软件包 | `plugin.json` + 声明文档和资源或公共 `loushang.plugin` package/resource 声明外观接口 | 只在独立管理时才有 | 声明式 | 模式、校验器和公开作者 SDK 已执行 |
| L2 Product 构建外观接口 | 小有类型的 Python Product 装配规格 | 可选内置 Plugin 或嵌入式贡献 | 声明式由默认缩写；只要求进程内代码需要单独验证宿主等效信任 | 嵌入式 -- -- 未推迟 -- -- Plugin 外观接口；Product -- -- 已执行的装配套 |
| L3 Worker SDK | 生成领域协议接口 | 通常是的 | 监督 Worker | Worker 契约稳定后 |

### SDK 设计规则

- 作者造型 API 表示意向：资源，工具包，能力提供方，要求，配置和执行请求。
- 构建者返回不可变可序列化的规格。它们不接收负责方，进程，审批，Sandbox，日志，关系图，注册表或敏感信息天体。
- `validate` 和 `inspect` 从来没有导入的作者代码。明确命名的符合性命令可以在真实的关卡下执行经核实的样本。
- 内建和外建的软件包编译为相同的声明 IR，并到达相同的负责方 admission/binding 路径。内建可能跳过远程获取和用户安装，但从未下游负责方校验。
- 嵌入式贡献直接编译为 Product 构建输入，不获取假 Plugin 实例。只有当 Product 故意暴露独立选择或生命周期时，才会生成一个嵌入式 Plugin。
- 生成的文件是可复制的，模式版本化的，并且可分解。Runtime 反射不是真理的来源。
- 高级 APIs 是带负责方限定；没有通用 `register(name, object)` 逃生舱门。

当前的公共包装声明 API；生成软件包交付物，而不是 Product 准入或 Session - 使用回执：

```python
from loushang.plugin import package, resource

plugin = package(
    id="com.example.review",
    version="1.0.0",
    contributions=[
        resource.skill(contribution_id="review", locator="skills/review"),
    ],
)
```

Product 构建输入在保留标识选择的同时保持同样小的尺寸。以下是由 Product 负责的构建外观接口伪码，而不是另一个承诺的模块或当前的公共 API：

```python
product = build_product(
    embedded=[resource.skill("skills/base/SKILL.md")],
    built_ins=[plugin],
)
```

第一个条目由 Product/Resource 装配拥有，没有 Plugin 生命周期。其二是真正的内置 Plugin，并且独立可见，可选择，可诊断，可撤销。

### 工具链契约

SDK 号舰装有一台模式编译器，校验器号舰能：

- 规范 manifest/IR 代次；
- 引擎版本和功能谈判检查；
- contribution/owner 和配置校验；
- 路径，大小，依赖和决定权林丁；
- 惰性清单预览和确定性指纹输出；与
- 在代表策略和封装配置下明确、选入执行符合性。

诊断信息使用稳定的代码，精确的 JSON 路径，可操作的补救以及负责的负责方。Plugin 作者不需要理解内部的代次或日志类来修复声明。

### SDK 稳定后兼容性承诺

| 接口 | 兼容性规则 |
| --- | --- |
| SDK 和引擎范围 | 一个稳定的 SDK 主要发出一个申报的 manifest/IR 射程；引擎范围中的软件包状态和宿主从未猜测兼容性 |
| 清单与声明 IR | 支持的版本精确解码；折旧的版本产生惰性诊断和迁移命令；删除或未知的版本在代码执行之前失败 |
| 弃用 | 非安全清除至少包括一个稳定的 SDK 释放和一个有文件记录的 Product 升级窗口，并带有固定装置；紧急安全拒绝可能是立即的，但需要稳定的诊断和补救 |
| 生成的 Worker client/server | 主要协议版本必须匹配；功能小项明确谈判；未知需要的功能在就绪状态和生成的代码携带其协议版本之前失败 |

兼容性固定装置既包括最古老的受支持者，也包括最先被拒绝的版本。编译器可产生新的规范交付物；运行时不默默重写已安装的清单，IR 文档或 Worker 帧。

## Product 角色

### 终端产品: Work 与 Coding

终端产品消费共享的生命周期，但选择自己的 Product 装配，默认值，提示词，工具，呈现和策略配置。

- Work 主要受益于技能，方法，连接器，领域资源以及监督整合。
- Coding 主要受益于语言服务，架构分析器，Tool/Command 包，仓库技能以及项目范围资源。
- 两者都暴露了一条连贯的 list/inspect/enable/disable/update/explain 旅程。
- Product -- -- 共享有类型的状态的特定 UX 项目；它不拥有另一个 Plugin 注册表或生命周期写入方。

基础 Product 仍然有用，每个可选的 Plugin 禁用。对于 Coding，Product Kernel，agent/session 编排，最低强制系统提示词，恢复路径仍然为 Product 负责。`coding.base` Plugin 可以提供 selectable/default 资源和工具的贡献，但是它不能成为 Coding ProductKernel，也不能成为一个可用 Product 的唯一路径。

### 服务端产品

服务端部署再利用清单，声明 IR，准入，精确的负责方绑定，工作进程和审计证据，但通常用管理的策略和预先批准的部署配置替换交互式提示词。他们还需要租户隔离，配额，车队推出，健康汇总，上演修订版本推出，并集中撤销。

租户，部署，节点，Session 和 Agent 作用域必须明确。安装在服务端车队的软件包不能为每个租户启用，而租户决策不能扩大部署策略。Worker 进程隔离本身并不能确定租户的担保；OS/container/identity 边界必须与部署威胁模型匹配。

## 配置，凭据和可变状态

Plugin 配置是带有层，负责方定义优先的一款有类型的模式。宿主计算，指纹计算预检前有效的配置；Plugin 代码只接收用于其贡献的已验证子集。

配置作用域，软件包安装作用域，Plugin 理想的状态作用域，运行时实例作用域和资源优先是独立的轴。UI 可以将它们放在一起，但不得相互推断。

凭据是引用到由宿主负责的提供方，从不清单升或环境环境承诺。可变元件数据属于 Plugin 键入的命名空间版本下准确的领域负责方以及由负责方定义的有效安全作用域。作用域包括租户、部署和运行时实例。凭据句柄，工作进程，远程客户端，缓存，迁移和清理工作绑定在同一作用域。

交叉租户 Worker，连接池，缓存或可变状态共享被默认拒绝。特定的负责方协议可能只允许使用经证明的数据隔离和明示的部署策略。更新迁移，配额，备份，删除和恢复仍为负责方定义。Uninstall 不默默删除可变数据。

## 诊断信息与 Model 可见性

每个管理层接口读取一个单独的事实的单相关投影，用于：

- 交付物核查和保留；
- 想要的安装和选择；
- 使用预检、策略、审批和执行；
- 负责方准入和挂载代次；
- Worker/process/Sandbox 状态；
- 重新启动、排水、停用、清理和数据删除债务；与
- 对模型可见的资源和工具来源信息。

投影报告是 Skew 而不是隐藏它。例如，更新的想要的修订版本可能与前一个修订版本所钉的会话并存或者一个残疾的 Plugin 可能仍在耗尽旧的负责方代次。

只有内容和能力实际供应给一个模型调用输入 Model 输入持久化，包括完整的工具定义和模式，而不仅仅是他们的名字或 Plugin 指纹。指纹仅是补充来源信息。回放使用已承诺的不可变输入，从不重新打开当前 Plugin 软件包。单是 Plugin 清单概要是不够的回放证据，敏感信息或私有的环境值从未输入正常的模型输入。

## 影响与取舍

架构型机车在内部故意更为严格，在外部则更为简单。作者可以从一个目录开始，进步到一个声明式软件包，只有在必要的时候才使用生成的 Worker SDK。Product 战队可以在不创建特制运行时的情况下进行内置和嵌入式内容的运输。操作方得到准确的 desired/effective/retirement 解释和失败时拒绝操作执行。

成本是新贡献和 Worker 协议需要负责方特有契约，并不是每个更新都可以热拍 Session。这一成本获取了高度的凝聚力、明确的决定权、确定性恢复和一个 Plugin 系统，其方便程度并不取决于无形的特权。

# A0 · AppHost 的接口与约束

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/contract-model-a0.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/contract-model-a0.md)（机器辅助翻译）

## 设计目的

A0.1 为后期 Product 路由创建最小的依赖安全扩展接口。A0.2 承认不可变代次和路由精确 Session 候选项。A0.3 拥有规范实时运行时绑定和嵌入式配置附着。A0.4 将一个明确的托管配置映射到由 AppServer 负责的结构端口。无执行 Product 发现，持久化，进程启动，服务端协议或生产装配。

## 契约分组

### 标识与发现值

`SessionIdentityEnvelopeV1` 搭载一个模式版本，明确 Product，Product 兼容性标识，连续性和 Session 标识，加上绑定的不透明提供商和定位符。它携带的不是路径，凭据，载荷，可变的运行时状态或信任决策。

`SessionCandidateRefV1` 识别出一个已经预测的 source/candidate 及其准确的修订版本。`SessionIdentityProjectionV1` 结合了引用，发现作用域，候选项模式和可选消息封装。兼容性条目无消息封装为 `migration_required`；规范可回收的条目必须有一个。AppHost 从未从作用域 enum 中得到根目录。

`SessionCreateRequestV1` 为新 Session 加上已经 authenticated/admitted `creator_scope_id` 和可信任的边界 - mind，high entropy `operation_id` 搭载了明确的 Product 标识。G12 为托管的创建增加了可选的 `requested_continuity_id` 和 `requested_scope` 限制；它们在同一创造如果存在的意图内旅行，路由器在 Product 工厂副作用之前检查产生的规范投影。令牌和约束都不是授权声明。注入的规范 Session 负责方使用植根于 `(product_id, creator_scope_id, operation_id)` 的完整的请求作为幂等性标识，并保留映射。Product 选择后，AppHost 将请求与描述符的兼容性标识结合为 `SessionCreateIntentV1`；规范负责方在解剖学上确定消息封装中的标识。同一键冲突的不同意图。负责方在恢复或重试上返回同样准确的 candidate/revision。AppHost 不铸造路径，Session ID，连续性 ID，提供商定位器或持久化决定权。提交返回前取消或崩溃，因此留下一个可回收的持久化标识，而不是一个孤零零的重试模糊。负责方为持久化 Session 生命周期保留映射；操作标识在创建者作用域中从未重复使用，在不同的创建者作用域中相同的操作令牌不能别名 Session。

### Product 与配置值

`ProductDescriptorV1` 识别一个 Product 兼容性边界和它支持的配置 IDs。`ProfileDescriptorV1` 识别出一个正交交付配置。两者都只使用数据，不含导入路径或可调用对象。

`ProductRegistrationV1` 配对为一对描述符，已经允许进程本地 factory/validator/importer 端口，并装有标的准入代次来源+其具体冻结 `AdmissionIdentityV1` 快照。`ProfileRegistrationV1` 对一个配置工厂也一样。信任的外部装配创建注册；AppHost 执行无软件包发现。

### 所需端口与提供的端口

- `SessionIdentityCatalogPortV1` 列出绑定的投影，并打开一个精确的候选项引用或者要求规范负责方从一个明确的 `SessionCreateRequestV1` 中薄荷一个新的候选项。
- `SessionCandidateLeaseV1` 支持最后的 `verify_current`，一个声明和幂等的关闭而不透露一个路径或存储。
- `ProductCandidateValidatorV1` 借用一个声称的创建或恢复候选项，并返回一个单独拥有的 Product 仅在 Product/continuity 校验之后打开的候选项。
- `ProductFactoryV1` 返回一个范围为 Product Runtime 句柄。
- `ProductCompatibilityImporterV1` 通过规范目的地负责方执行未来的明确复制第一导入。
- `ProfileFactoryV1` 只收到 `ProductProfileBindingV1`，一个限制不拥有的视图，没有运行时关闭的能力，并返回一个可独立放行的配置租约。
- `AdmissionGenerationSourceV1` 是借入的标的来源。后目录验收获得自己的独立 `AdmissionGenerationLeaseV1` 披针；获取失败时不发生所有权转移。在发布之前，它必须读出返回的租约标识一次，并匹配代次，主题类型，而主题 ID 准确对应注册快照。错配被关闭并被拒绝。
- 准入，候选项，运行时和配置租约具有负责方特有，幂等的近语义；无租约可与另一个互换。

A0.1 定义了这些形状，但在其上引用的不是副作用含有操作。目录输入校验只读取凝结的准入标识快照；信任的装配负责提供相应的已经获得的来源。校验从不读来源属性，也不获取或关闭一针。

AppHost 核心导入既不是 AppServer，也不是 Hosting。亦为导入号，无 Harness 号，AppService 号，UI 号，Plugin 实现号或具体产品软件包号；可选边缘属于后期的适配器切片。

## A0.2 目录与路由器

`AppHostCatalogV1` 拥有一个活跃的不可变注册代次。准入每 Product 和配置获得一个独立披针，每个返回的标识精确读一次，并将代次对象类比较，将主题 ID 与冻结的注册比较。发布只在所有针过后出现。错配，来源停用，取消或无效的清理能力发布无；回滚尝试每一个获得的固定句柄按反序排列。清理失败作为闭合的 `cleanup_incomplete` 证据保留，只有安全的初级类别和债务计数，从不为外部的异常链。

替换在准确的代次 ID CAS 之前承认其新的代次。成功 CAS 路由新作品只给新不可变快照退役老由目录负责的固定句柄。私有的路由租约拥有一个单独的主题针，因此停用不能关闭，变更，也不能重新瞄准一个准备的路由。目录型自有底针仅证明代次保留；它从不冒充路由排水管。

`AppHostRouterV1` 每操作需要一个明确的 Product。恢复时先固定显式选择的 Product，打开唯一精确匹配且不含路径的候选项，检查其封装，完成最终校验与认领，然后只调用该 Product 的候选项校验器。创建先执行只读幂等性查找而不获取当前 pin。只有缺席的记录将 Product 和调用与描述符兼容性标识创建- if- 缺席。恢复只在找到持久化候选项后将当前 Product 标定。明确迁移需要迁移专用候选项和被接纳的由 Product 负责的导入商。无分支生成一个 Product，导入 Product 模块或引用一个 Product/profile 工厂。

成功返回一个独立拥有的实现最小公共 `PreparedProductRouteV1` 协议。它保留了开口的候选项，声称的候选项，请求租约以及准确的路由固定句柄，但只暴露了冻结的 descriptor/generation/binding 标识加近。A0.2 手无工厂或 Product 执行能力。关闭以反向购货订单结算这些负责方。失败和取消在收尾之前的路由器 -- -- 拥有 -- -- 清理注册表中注册每个实际获得但未公布的负责方；失败的项目仍然可以通过 `settle_pending_cleanup` 和路由器关闭重试，而成功的项目则永远不会重复。

由 AppHost 负责的可选 `HarnessAppHostSessionAdapterV1` 集成位于 AppHost 核心之外。外部装配明确将已有的 `SessionDiscoverySource` 标识与 AppHost 作用域绑定；适配器向现有的目录负责方询问它的边界，减缩的投影，在私家租约下保留了确切的不跟随修订版本，并只将当前 JSONL 候选项暴露为 `migration_required`。它不生成 cwd/home 根目录，重新扫描目录，创建索引或将候选项令牌解释为路径。一个迁移候选项只有在一个完整的 pre/post Stat-stable 从相同的无后描述符读取后才能被接受，以由 AppHost 负责的 `HARNESS_SESSION_SNAPSHOT_MAX_BYTES_V1` 常数(8 MiB)为界。声明交给 Product 密封字节，绝不是可变的描述符或路径；超大小或读时变更失败时拒绝操作。规范 create/recovery 是可选注射的负责方，但默认仍然缺席。每个返回的规范负责方都会绑定在静态关闭的描述符上，并在适配器的私有待发清理注册表中注册，然后才能验证其投影或剩余的回调。因此，被拒绝的返回即使在第一次关闭失败或取消时仍然可以重新进行，而不要求路由器接收。适配器's close 隔离标记新的调用，加入飞行校验，并解决注册表；并发收尾加入了相同的尝试和重试，只有未解决的负责方。除非明确注射，否则规范委派缺席，并在8 并发提供商调用时被 `HARNESS_SESSION_MAX_ACTIVE_CANONICAL_OPS_V1` 封顶。以后每一次提供商调用首先排出现有未公布的清理债务；如果债务仍然存在，则调用在进入提供商之前失败。由于每个返回的原始仍然在校验之前被采用，并发许可绑定也约束了注册表强引用。适配器型机车本身没有生产使用方。

在 POSIX 上，描述符 close 有一个内在模糊的错误边界：即使 `close(2)` 报告失败时，内核也可能已经释放了描述符。私有描述符负责方在解剖学上在 syscall 之前放弃它的整数。它记录是失败的尝试，但从来没有重试那样的整数，避免了意外地关闭一个后来再利用的描述符号码。

## A0.3 实时绑定与嵌入式配置

`AppHostRuntimeV1` 拥有一个 `AppHostRouterV1`，一个规范实时绑定注册表，供应的目录。公用 create/resume 附着调用先输入一个运行时准入隔离标记。恢复打开准确的与请求绑定的候选项，并在当前目录获取之前获得完整的键。创建保存它的 A0.2 查找第一个规则：一个回收的持久化候选项生成它的键而不包含当前准入，而一个缺席的幂等性记录则在创建 - if - acident 之前获得一个临时的当前运行时绑定。

注册表将每个绑定键线性化一次。第一个调用方安装了一个负责方任务，并构造了一个范围 Product Runtime；并发调用方屏蔽并加入该任务。服务员然后通过绑定保留的校验器验证自己的最终候选项。一个回收的创建调用方在使用现有的绑定之前释放任何临时的当前绑定。失败的构造被移除而不是缓存，取消不能放弃一个已公布的附着：负责方操作完成，关闭这个精确的附着，并重提取消。

一个缺键架构保留一个全代次运行时绑定，其中包含一个单独的精确的 Product 披针和每个支持的配置工厂的单独精确的披针。这与目录的底针不同。目录替换器可能退役这些底针，但现有的绑定仍然只能通过它的不可变保留 Product/profile 回调来验证和附加。它从不咨询，也不向新的代次倾斜。

Product 工厂借用了一个冻结的开口候选项视图。它返回的运行时必须暴露准确的绑定键，一个非拥有的 `ProductProfileBindingV1` 和一个幂等的原生异步关闭的描述符。选定的配置工厂只借到冻结的视图。其返回的租约必须状态精确的配置 ID，提供非拥有的 `profile_binding`，并近亲。公共 `AppHostSessionLeaseV1` 只曝光 descriptor/generation/key/profile 标识，借来的配置绑定，并关闭；它不能关闭 Product Runtime。

每个附着都有单调的私有令牌。关闭和过期重复关闭的释放精确的附着。配置拆卸从不关闭一个实时的 Runtime；只有明确的 Session 关闭或进程关闭隔离标记附着准入，等待已经获准的 validation/profile 工作，关闭所有配置租约，然后关闭范围 Product Runtime。完整的代次绑定只有在运行时关闭成功后才会发布。尚未解决的依赖性关闭隔离标记先决条件释放，仍然可以重试。

`AppHostShutdownBudgetV1` 总供应量有限，每阶段单体供应量为截止时间。并发关闭调用方加入一个操作。隔离标记阶段和排水运行时准入阶段，关闭绑定，关闭路由器清理阶段，然后每依赖个阶段都收尾下来后，才关闭目录阶段。阶段仍为其任务所有；稍后的关闭重试或重新加入。仅限值 `AppHostShutdownReportV1` 记录关闭的阶段标识符。它从未将进程，传输，Session 持久化或 Product 证据视为可互换。

Product，配置，Session 和清理回调执行时没有 AppHost 负责方锁持有。上下文推广的运行时回调领域隔离标记拒绝递归附体，Session 关闭，待发清理或进程关闭调用在同一运行时上，他们才能等待自己。

## A0.4 托管绑定器

`loushang.appserver.ports` 拥有不可变通用的 `AppServerProductPortsV1` 布线绑定及其决定权无关 Session 标识。这是一个契约专用 AppServer 切片：它包含没有协议，AppService，监听器，连接，认证，分帧，传输或者守护进程运行时。通用 Session、Work、投影和可选的相互作用类型参数保留后期 AppService 契约所选择的具体结构类型；绑定不是 `dict`、`Any`、通用命令或生命周期负责方。

可选的 `loushang.apphost.hosted` 模块是唯一的 AppServer 使用方。`AppHostHostedBinderV1` 借用一个 `AppHostRuntimeV1`，并选择一个明确的托管配置 ID。配置的外侧集成工厂将 Product 运行时视图映射为 `AppServerProductPortsV1`。绑定器检查精确的 Product/continuity/Session 标识，返回一个拥有的托管附着，否则在返回一个关闭的 `profile_unavailable` 失败之前关闭附着。它从未引用结构端口，解析一个 App 协议，构造 AppService 或拥有传输状态。AppHost 的核心外观接口和 AppServer 都无法导入此可选边。

## 不可变目录输入

`AppHostCatalogInputV1` 接受一个 Product 注册的绑定 Tiple 和一个配置注册的绑定 Tiploe for 精确一个代次。它拒绝接受以下情况：

- 空或变形的代次和契约标识；
- 非圆形或超大小的注册输入；
- 重复 Product 或配置 IDs；
- 注册准入标识快照为另一个代次申报；
- 注册准入标识快照，其对象与描述符型和标识不匹配；
- Product 引用至配置不在同一快照中；与
- 不兼容的契约版本。

经验证的对象仍为输入值，而非注册表。它没有查找，替换，变更，停用，默认或工厂调用行为。它的准入来源是借来的。A0.2 必须在发布之前为每个被接受的注册获得一个明显的自有标针，并将返回的租约的具体标识与被冻结的注册快照进行精确的比较。获取期间如出现不匹配、停用、失败或取消，则不发布任何信息，并关闭已返回的所有固定句柄；拒绝让每个来源带有可信任的外部装配。

## 借用与所有权语义

每个有效的步骤都是不消耗的。`claim` 返回一个单独拥有的声称的候选项，而请求租约则保持调用方负责。Product 校验器借用者主张候选项，并返回一个单独拥有的打开的候选项。Product 工厂借用了打开的候选项，并返回一个单独拥有的运行时范围。配置工厂只接收运行时的非拥有的配置绑定，并返回独立拥有的配置租约。

在成功时，失败或取消关闭调用方以反向顺序一次获取值。被调用者从不关闭借来的输入；失败或被取消的被调用者会结算其未公布的部分资源并返回未拥有的输出。仅活注册表就关闭了范围运行时。配置租约不能关闭或冒充负责方。

## 校验规则

- 稳定的标识符使用小写 ASCII letters/digits + `._-`，从一个字母或数字开始，并绑定在 128 字符上；
- 不透明查找令牌为 ASCII 令牌 - alphabet 值；Session，连续性，操作，代次，定位器，候选项和修订版本令牌从未被直接解释为文件系统操作符；
- 操作 IDs 至少包含 22 令牌字符；相信边界薄荷至少 128 位元的，在创建者作用域中从未再使用过；
- 收集是准确的不可变拖拉、绑定、无重复，并保留其调用方宣布的顺序；
- 注册副作用端口暴露自定义的原生异步方法；校验静态检查描述符，从不执行属性或动态属性钩子；
- 校验读作没有环境，cwd，home，文件系统，注册表，网络，时钟，随机来源或 Product 模块。

## 失败与观测结果边界

`AppHostFailureCategory` 是一种封闭的跨产品 routing/lifecycle 分类法。`InvalidAppHostContractError` 只保留一个有界限的稳定字段名称和一个封闭的 `InvalidAppHostContractReason`；碱性错误文本仅来源于其关闭的类别。没有公共架构师接受自由形式消息，也没有异常保留一个被拒绝的值或任意的理由载荷。`AppHostObservationV1` 只包含边框组件，状态转换，标识，代次以及关闭的失败字段。它包含没有消息，细节，路径，环境，Product 载荷或授权声明。

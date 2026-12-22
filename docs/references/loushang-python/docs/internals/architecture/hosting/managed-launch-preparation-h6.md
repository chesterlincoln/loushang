# H6 · 受管进程的启动准备

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/managed-launch-preparation-h6.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/managed-launch-preparation-h6.md)（机器辅助翻译）

## 设计目的

H6 弥补了已执行的 Hosting 子项会场所有者和一个调用方之间的机械差距，这需要路径稳定的可执行性，cwd，继承的资源以及封装发出力学。它这样做时没有将策略，审批，授权，Sandbox 策略，Product 激活或 Worker 的含义转移至 Hosting 中。

该文件修正了职责和证明义务。它故意不保留 Python 类名称，也不保留声明，即当前 Linux 专用 Harness 密封描述符实现是十字平台契约。

## 基本决策依据

1. ** 计量留在调用方；机制与 Hosting. ** 调用方决定是否允许发出以及哪些限制是强制性的。Hosting 只拥有实现准确的公认规格所需的 OS 资源和操作。
2. **租约不透明跨越职责归属边界。** 原始描述符、手柄、处理对象、可变路径、派生器和后端实例从来不是公共的契约字段。
3. **准备是请求绑定式和单用途式。** 租约绑定式是完全正常化的请求，准备规格指纹，选中的后端标识和一个新鲜尝试标识。它不能被重放，重新瞄准，复制到另一个宿主或者在任何创建子进程尝试之后重复使用。
4. **最终核查与副作用.** 标识相邻，要求的原生属性在端点创建后和紧接唯一 OS 创建子进程操作之前重新检查。失败在报告前关闭每个获得的资源。
5. **要求是指失败时拒绝操作.** 无支持的捕捉，封存，句柄转移或树职责归属永远不能回到可变的路径，环境继承，stdio 汇合，TCP 或较弱的后端。
6. **证据没有获得决定权.** Hosting 可以报告有绑定的事实，例如获得、核实、消耗或关闭的材料。只有调用方才能将自己的回执解释为审批，授权，Sandbox，Worker 或 Product 证据。
7. **五元的模型在发现反驳前保持稳定。** 契约模型拥有中性形状；平台适配器 Set 拥有原生 acquisition/transfer；进程和 Session 负责方消耗材料。H6 不通过命名新的能力来创建通用的 Sandbox 或第六对等组件。
8. **一个创建子进程拥有一个继承的清单.** Endpoint 资源和不透明准备资源在 Hosting 内部被合并为一个私有的精确允许列表。重复槽位，descriptor/handle 别名，stdio 碰撞，一个已经消耗的资源或者在 OS 创建前任何环境额外失败。
9. **标识覆盖执行闭合.** 当一个封装的启动器，脚本解释器，运行时加载器或平台图像依赖被替换时，仅冻结最后的载荷是不够的。每个支持的准备配置名称它所证明的确切执行闭合标识；未知或未经证实的链条失败时拒绝操作。
10. **Capture 是保留范围并受约束的。** 接收 Process/Child Session 宿主签发只为一个已经保留了的开始事务捕获决定权。能力有相同的后端标识和固定的资源限值，与事务终止，不能预先分配到宿主容量旁的无约束池。
11. **在取消可以降落之前附加了获取。** 捕获后端同步地将每个获得的原生资源在获取后的第一个取消点之前附加于接收的保留。调用方只收到不透明绑定令牌；它从未暂时拥有可执行文件，cwd，令牌，配置或继承材料。如果调用方在抓取后升起或取消，但在返回其准备租约之前，保留已经具备回滚所需的一切。

## 职责边界

| 关切 | 小学负责方 | 协作者 | 明确的非负责方 |
| --- | --- | --- | --- |
| Product/Plugin 选择和推出 | Product/Harness 装配 | 领域适配器 | Hosting |
| 策略、审批、与授权 | Harness 权限负责方 | 产品策略 | Hosting |
| 选择和语义学证据 | Harness Sandbox 负责方 | 产品策略 | Hosting |
| 中性准备规格和租约词汇 | `HOST-CMP-CONTRACT` | 值得信赖的使用方 | Product 目录 |
| 原生 executable/cwd/resource 获取和标识重新检查 | `HOST-CMP-PLATFORM` | 进程宿主 | Harness Worker |
| 精确创建子进程和进程树职责归属 | `HOST-CMP-PROCESS` | 平台适配器 | 沙箱策略 |
| 准备 + 端点 + 进程事务 | `HOST-CMP-SESSION` | 进程/Endpoint 宿主 | 领域代次负责方 |
| Worker 握手，恢复并重新启动 | Harness Worker 主管 | Product/领域适配器 | Hosting |
| 能力代次发布与停用 | 精确 Harness/领域负责方 | Worker 适配器 | Hosting |

Sandbox 负责方可能发行一个签名或能力绑定的 requirement/receipt 给信任的装配，但 Hosting 既未验证其业务含义，也未发布。反之，Sandbox 负责方在 Hosting 接受职责归属后，不保留或转让生原生发出资源。

## 双边准备边界

被接受的 H0--H5 `LaunchPreparationPort` 仍然为调用方负责：它选择准确的 wrapper/containment 请求，验证调用方的回执，并拥有语义清理。H6 只增加了一个互补的由 Hosting 负责的一发捕捉能力，用于信任的装配，用于已经保留的开始事务。调用方可以请求捕捉被接纳的 executable/cwd 标识，并指那些资源到有类型的不透明绑定槽位；它不能读取他们的 descriptor/handle 值，也不能把它们交给不同的派生人。

由此产生的准备租约因此加入两个负责方而不混合其含义：

- 调用方半部拥有重写准确的请求，决定权重新验证，封装计划意义以及调用方清理；与
- Hosting 半拥有原生资源收购，私有创建子进程绑定，单用途消费以及原生清理。

直到 `prepare_managed` 返回一个结果，任何一个调用方语义候选项仍然是调用方负责。一个在捕获后升起或取消的受控准备适配器必须通过自己的取消安全负责方操作关闭该候选项；Hosting 同时卷回所有已经附在保留上的原生材料。结果返回及其绑定消耗后，加入的准备租约同时拥有清理路径。

H6.1 必须选择并证明一个常见的装配协议。候选项形状包括有类型的不透明绑定槽位或私有的双分发进入选定的后端。禁止更换字符串占位符、鸭有类型的生句柄载体和后端选项字典。H6.1 从不承诺的 POSIX 和 Windows 可行性探测器开始。这些探测器证实，一个私有核心可以代表附着，核查，声明，转移，并关闭两个平台系列；它们是对 H6.2 或 H6.3 的投入，而不是执行。只有在两个探测器都成功后，假背的 H6.1 才会冻结常见的核心。H6.2 和 H6.3 可以添加经过审查的平台私有的配置数据，而不修改该职责归属状态机或公用 H0--H5 契约。H6.0 没有保留公共田或符号。

捕捉能力是一种叶子资源操作。它不能保留 Process/Child Session 容量，调用要么递归宿主，从接收宿主中独立选择一个后端或者发布一个租约。这使得由调用方负责的准备回调无法重新进入事务负责方，并创建锁容量或后端标识周期。

不透明这里是 API 和职责归属的财产，不是敌对的同一种——进程 Python 安全边界。只有信任的装配及其准备适配器接收此对象；未信任的 Plugin 或 Worker 进程从未这样做。Sandbox/process 隔离仍然是未信任代码的安全边界。

## 不透明的捕获状态与资源移交

每个抓获决定权和抓获的材料都有一个序列化的负责方操作。规范状态机是：

```text
MINTED -> CAPTURING -> CAPTURED -> VERIFYING -> VERIFIED
                                            -> CLAIMED -> ATTACHED -> CLOSED
any pre-ATTACHED failure -------------------------------> CLOSED
ambiguous spawn/transfer -------------------------------> FENCED
```

- `MINTED` 被约束在一个保留，尝试和后端。抓获一次是合法的；第二次或并发调用在获取前失败。
- 后端在返回材料或达到取消点之前，在 `CAPTURING` 时同步引用保留附着回调。
- 核查和声明是一用途的操作，与完整的制备请求绑定。并发验证，声明，回放，重新瞄准或与单负责方操作的关闭时连接或失去；它从来没有执行第二个原生动作。
- 从 `CLAIMED` 到进程附着是后端不可中断的临界区，包括独占认领继承清单、唯一一次触发 OS 创建进程的副作用，以及同步的进程附着回调。只有结果已知且清理责任明确后，才能观察到调用方取消。启动尝试签发副作用发生前唯一有效的 `not-created` 回执。匹配的后端在 OS 创建进程前的最后一刻越过副作用边界。此后，只有当操作系统明确返回且没有需要管理的进程时，受信任的原生后端才能签发另一种“已收尾且无进程”的回执。出现附着凭证后，两种回执均无效。若副作用发生后没有回执或结果未知，状态进入 `FENCED`，绝不据此授予重试权限。
- 与 capture/verify/claim 的关闭时赛车等待负责方操作。它不得关闭一个描述符或句柄，其转移结果尚未解决。重复的关闭时加盟1幂等的清理操作。

资源类有明显的成功释放分：

| 资源类 | 父级创建子进程之前的负责方边 | 成功移交/释放 |
| --- | --- | --- |
| 可执行文件、cwd、launcher/interpreter 和加载器标识引用 | 保留范围捕获的材料 | 在后端确认 OS 消耗或复制准确的引用之后，才关闭父级副本 |
| 子项继承的 descriptors/handles | 一份合并旧版清单 | 仅转让准确的允许列表；在确认附着后立即关闭父级子项侧式副本 |
| 令牌，AppContainer/profile，命名空间，工作或等效的进程生命周期容器资源 | 缴获材料，然后附载进程租约 | 保留到完整的进程树退出和平台清理结算为止 |
| 调用方语义准备租约 | 调用方准备负责方，然后是进程租约 | 在附件进程定稿后关闭；如果发布从未发生，回滚期间关闭 |
| 不透明绑定令牌 | 对调用方可见但非拥有 | 保留离开 `CAPTURED` 或事务结束时过期 |

没有成功的路径留下只有回调本地变量拥有的原生材料。捕获获取失败无法关闭所有附带的物质缺陷，保留保留为清理债务。在端点获取之前，子会话保留区同样附有加入的原生加调用方准备，并一直保留到进程宿主接受。Process/Endpoint 清理债务按会话和来源的准确数额计算；一个无关的 `CLEANUP_FAILED` 异常从不被视为一个下负责方仍然持有资源的证明。

## 已接受契约属性

私有 H6.1 模式只表达 Hosting 可以机械执行的最小中性约束：

- 预期发出正常化 -- -- 请求指纹；
- 可执行文件内容和文件标识的预期值，没有对调用方可见原生 descriptor/handle；
- cwd 目录标识和访问意图，不通过暗示给予可写入的 cwd；
- 封闭式执行闭合配置，包括启动器、载荷和配置要求的任何 interpreter/loader 标识；
- 覆盖环境键、搜索根目录和依赖内容标识的闭合的 loader/search 策略，可影响已执行代码；
- 由信任的装配选择的精确要求的原生准备配置，而不是由环境回退选择；
- 端点和流契约已获准的有限继承的资源意图；
- 适用于观测结果的有界 attempt/correlation 标识；与
- 创建子进程之前获得的每资源个幂等的近路径。

每个配置必须要么将每个动态依赖绑在内容标识上，要么将其绑在不可变上，明确承认为平台图像信任根目录。它常态化或拒绝加载器影响环境，如 `LD_*`，`DYLD_*`，DLL 搜索控制，`PATH`，`PYTHONPATH`以及 language/runtime 预装路径。脚本或动态链接程序，其有效的闭合不能被证明为失败时拒绝操作，而不是静默地将"执行闭合"降为顶级的可执行文件。

契约不得携带 Product IDs，Plugin 声明，审批记录，凭据，任意环境发现，原始封装命令，原始平台句柄或后端选项的可扩展词典。平台——特定的私有代表可能更丰富，但仍落后于选定的 Hosting 后端。

现有的调用方——提供的 `LaunchPreparationPort` 仍然是语义上的隔离标记。H6.1 在保留 H0--H5 兼容性的同时，增加了一个单独的私有管理——准备端口和保留捕捉能力。原生 H6.2/H6.3 配置数据在后端双分发对应数据后仍为私有数据；任何作者造型字段的提升都是单独版本的契约决策。

## 成功交互

```text
Product/Harness composition
  -> select exact Product/contribution and obtain authority receipts
  -> Sandbox owner: build the admitted exact containment plan
  -> Child Session Host: start(exact request, preparation port)
  -> preparation port: validate caller meaning and invoke Hosting capture port
  -> Hosting Platform Adapter: acquire opaque executable/cwd/binding material
  -> preparation port: return exact rewritten request + joined opaque lease
  -> Inherited Endpoint Host: acquire the one child endpoint
  -> preparation lease: final request, identity, and native-property verification
  -> Hosting backend: build one collision-free endpoint + preparation allowlist
  -> Process Host: atomically consume preparation + endpoint inheritance at spawn
  -> Child Session Host: publish process lease + host endpoint
  -> Harness Worker supervisor: handshake and domain admission
  -> Product/domain owner: publish an accepted generation
```

第一个发布是 Hosting 资源发布。最终的发布为领域决策，位于 Hosting 之外。

## 失败、取消、与清理

一个负责方事务覆盖每个待解决的资源。在拒绝时，失败或取消其尝试均按此顺序可达到清理，除非原生后端证明需要更严格的命令：

1. 防止子会话发布并标记消耗的不透明准备；
2. 如果创建子进程越过 OS 创建边界，则请求终止、强制终止并回收一个附加的进程树；
3. 关闭未使用的子项端点和宿主端点；
4. 关闭原生可执行文件、cwd、token/profile 和封装资源；
5. 关闭调用方准备租约和释放容量；与
6. 以清理上下文传播初级有类型的失败。

调用方取消只有在拥有的清理结算后才能重提。不确定的创建子进程或清理结果隔离标记的 host/attempt；它从未授权在 Current 负责方上的重试在同一尝试内。

## 激活隔离标记

H6 是必需的，但对于 PLC9C5 还不够。Product/native Worker 激活需要单独的由 Product 负责的变更，消耗 H6 证据，绑定精确的领域适配器和代次负责方，供给恢复和回滚回执，并经过原生交叉入口符合性。以上限定的原生操作方采用并不是普遍推出的。通用路由号：

- `WorkerHostingActivationV1.owner` 仍为 `"current"` 至默认；
- 选定的 Hosting 失败从不回到相同的尝试内；
- 没有环境变量，自动检测或缺失配置使 Hosting Worker 负责方成为可能；与
- PLC9C5 Product activation/platform 缺位保护机制在单独接受的原生作用域之外仍保持这一通用路由的完好；精确的 H5 使用方检查记录的 A63 异常。

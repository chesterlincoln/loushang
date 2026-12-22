# H5 · 显式启用的 Harness 工作进程适配器

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/harness-worker-adapter-h5.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/harness-worker-adapter-h5.md)（机器辅助翻译）

## 用途和边界

H5 允许 Harness 的 Worker 监督器使用具备原子性保证的 `ChildSessionHostingPort`，Worker 语义仍归 Harness。H5 只新增迁移接口，不负责激活 PLC9C5 Product。下表记录 H5 最初的交付范围，不能据此判断后续调用方均未接入。H5 分为三部分。

| 切片块 | 交付 | 已排除变更 |
| --- | --- | --- |
| H5a | `ManagedWorkerSessionLaunchPort`、Current 兼容性、Hosting request/session 适配器和主管 `start_session` 入口合计 | 没有生产装配，Sandbox 决定权移动或旧的入口清除 |
| H5b | 可执行文件 Current 负责方对 Hosting 负责方兼容性矩阵 | 没有声明丢失的封存描述符传输已解决 |
| H5c | 明确带类型的负责方选择，无路径诊断信息，no- 回退路由以及粘性的未来尝试回滚 | 无环境可变激活，启动中回退或默认变更 |

现有的 `WorkerSupervisor.start(launch_port, transport, ...)` 仍然是 Current 入口和默认行为。它将其单独提供的进程和传输调整为内部的合计接口。在最初的 H5 交付时，没有生产 Product 装配：Product，Sandbox，宿主 RPC 和能力发布调用方都在那个切片之外。

## Current 有界接入: 显式操作方查询

先前的清晰 Product 查询已经使用过 Hosting 适配器了
[A63](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/worker-product-runtime-convergence.md#26-a63完整单次查询接通原session)
将其完整的生命周期移动到现有的 Session 负责方。被接受的非 Worker Harness 使用方是 `loushang.harness.session._worker_operator_query::SelectedWorkerOperatorQuery.query`，使用 `HostingManagedWorkerSessionAdapter`。Coding 的显式原生 CLI 查询提供一个选定的 Product 回执，接纳来源，原生准备并开始关卡。Session 保留原来的主管，C5 和关系图协调以及逆清理；Worker 和 Hosting 仍然是机制负责方。

此路径不即时化 `WorkerHostingActivationV1` 或 `WorkerSessionOwnerRouter`。普通启动和通用 H5c 默认仍为 Current。操作方使用单独审查的原生准备路径；它不能使 H5 的一般密封描述符转移具有代表性，不能替换所需的 Sandbox 证据，也不能显示 H5c rollout/rollback。失败的操作方尝试追随其原选的负责方清理和错误处理；它从不换到另一个负责方发出台。

因此，架构检查只允许现有模块的适配器引用检查。其他非 Worker 使用方，包括 Activation/Router 引用在同一模块中仍然禁止。Hosting 仍然不得导入 Harness。

## H5a 聚合 Worker Session

`ManagedWorkerSessionLaunchPort.start` 返回一个 `ManagedWorkerSession`，其中包含机制边界上方所需的全部三个视图：

- 不可变 `WorkerLaunchEvidenceV1` 准确的被接纳尝试；
- `ManagedWorkerProcessControl` 用于等待、终止和定界诊断信息；
- `WorkerFramedTransport` 用于现有的 Worker 协议负责方；
- 合计 `terminate` 和 `close` 操作。

Current 兼容聚合组件沿用原有的管理顺序。启动失败时，在返回之前先关闭调用方提供的传输。Supervisor 出现终态故障时，先关闭传输，再沿用现有的关闭回退机制终止 Current 进程。`bind_current_worker_session_port` 函数只组合可信装配逻辑已经持有的启动和传输能力，不授予新的进程创建权限或端点权限，且只能使用一次。

Hosting 适配器映射只包含一个已装入的 `ManagedWorkerLaunchRequestV1`：

| Worker 事实 | Hosting 材料 |
| --- | --- |
| 精确运行时可执行文件 | 单要素绝对值 `argv` |
| 精确软件包修订版本根目录 | 绝对值 `cwd` |
| Worker 环境 | 完整空环境 |
| Worker 协议通道 | 继承的端点与 `stdin=CLOSED`，`stdout=DISCARD` 键 |
| 诊断信息 | 显式 `stderr=PIPE` |

注入的 `LaunchPreparationPort` 仍然是调用方的能力。适配器检查在事务前接受了 Worker 运行时证据，并在 Hosting 的最终 `verify_current` 围栏再次接受了。它既不产生审批，封装，也不产生可密封执行的证据，也不推断出一个来自 `argv` 的本地描述。关于成功与否，端点字节适配器代表接近完整的 `ChildSessionLease`；它从来没有关闭端点领先进程。

主管在进入握手前验证返回的集合证据。分帧，协议方向，握手标识，心跳，关联，日志状态转换重启预算，栅栏，领域发布仍为 Harness 职责。

## H5b Current 与 Hosting 兼容性矩阵

| 关切 | Current 负责方 | H5 Hosting 负责方 | H5 结论 |
| --- | --- | --- | --- |
| 已获准 Worker 标识与证据 | `ManagedWorkerLaunchPort` | Harness 适配器绕会话端口 | 等值并重新检查 |
| 强制审批 | 进程授权网关 | 必须由注入的准备能力提供 | 保留边界；H5 没有通用 Product 绑定器用品 |
| 需要的 Sandbox 封装装置 | 负责方最小计划经 Sandbox 验证 | 准备必须实现等效的 Hosting-消耗性发出 | **残渣** |
| 密封可执行文件并绑定 cwd | 私有保留 POSIX 描述符 | Hosting v1 request/backend 无法继承这些 Harness 描述符 | ** 不具有代表性；生产 Hosting 负责方不可用** Current 描述符路由 |
| 进程与协议传输发布 | 单独提供给主管 | 一个原子 `ChildSessionLease` | Hosting 成功启动后更强 |
| 进程树清理 | Current 进程宿主 | H4 平台进程负责方 | 等同契约，单独证明平台机制 |
| 端点清理 | 传输由调用方管理 | H4 聚合组件先关闭进程，再关闭端点 | Hosting 提供更强的原子性保证 |
| Worker 分帧与握手 | Worker 主管 | 同名 Worker 主管 | 不变 |
| 失败词汇 | Worker/进程错误 | Hosting 开始错误映射到稳定的 Worker 绑定代码 | 兼容，原始平台文本仍然隐藏 |
| 默认路由 | 现有设计 | 仅通过明确的带类型的选择 | Current 仍为默认 |
| 回滚 | 装配替换 | 粘性选择器只影响未来的尝试 | 无双负责方回退 |
| Product 和原生证据 | 单独通过准入的 Product 事实 | H5 本身不提供证据。显式接入的操作方使用自己的原生准备流程。| 通用迁移另行处理 |

以粗体标出的差异是有意保留的，可通过执行验证。H5 没有通过可变的路径作为密封可执行文件的替代品，使用 `close_fds=False`，暴露生句柄或者将通用准备端口作为 Sandbox 的证明。后期的契约必须引入单独审查的不透明准备能力，Hosting 的精确平台后端和 Sandbox 都可以在 Current 密封的迁移通用描述符路由之前消耗。上文单独审查的原生操作方没有消除这一代表性差距。

## H5c 选择、诊断信息、与回滚

`WorkerHostingActivationV1()` 默认选择 `current`。要选择 `hosting`，必须在可信的组装阶段显式提供类型化取值，并注入 Hosting 会话端口。缺少必要条件时抛出 `worker_hosting_owner_unavailable`。环境变量、配置文件查询、根据 Product 名称或平台作出的推断以及隐式可用性探测均不得改变默认选择。

`WorkerSessionOwnerRouter` 快照选中的端口在等待开始前同步。它从未在任何失败或取消之后的重试其他端口。这使得一个逻辑尝试无法获得两个进程，两个端点或两个清理负责方。

`rollback_to_current` 是幂等的，并永久地将路由器加到 Current 负责方。已捕获 Hosting 的尝试继续原负责方；以后才开始观察增量选择代次。重现 Hosting 需要新建一个在新就绪状态决策后明确配置的路由器。

`WorkerHostingSelectionV1` 只曝光了版本，requested/effective 负责方，Hosting 可用性，回滚状态，代次以及一个关闭的诊断码。它包含没有可执行文件，cwd，环境，Plugin 标识，会话 nonce，原生句柄，异常文本或协议载荷。

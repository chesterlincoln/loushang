# G16 · 支持断开和重连的本地托管工作区

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/detachable-local-workspace-g16.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md)（机器辅助翻译）

## 结果、要求与范围之外

一个显式启动的本地应用可以托管多个具名 mux 和真实的 Product Session。两个终端客户端可分别控制不同的 mux。关闭某个终端只释放该终端的控制权。已受理的任务仍由应用继续执行。新连接通过新的快照屏障附着。应用重启时恢复 G13 期望状态和规范 Session 历史，不恢复进行中的执行。

| ID | 验收条件 |
| --- | --- |
| `G16-LOCAL-AUTH` | 仅可使用本地端点字面；wrong/stale 凭据，回放，反射和未认证的操作在语义准入之前失败 |
| `G16-PRIVATE-RECORD` | 凭据是从创建开始的私有，精确的根目录，有界限的，不跟随的和实例栅栏的；不安全 POSIX 模式或 Windows DACLs 失败时拒绝操作 |
| `G16-PROFILE` | 可分解的谈判不同于前台-stdio/v1；既非配置无声变更对方的 EOF 或 Ack 契约 |
| `G16-MULTI-MUX` | 一个应用管理多个名称和并发 Session。独立客户端分别控制不同的 mux，无须额外启动应用进程。|
| `G16-CONTROLLER` | 一个 mux 只能由一个客户端作用域控制。其他客户端会收到 AlreadyAttached。所有变更都受作用域限定，包括轮次以外的操作。|
| `G16-ACCEPTED-WORK` | 应用程序的准入点传输接受了连接的取消生命周期的工作；没有连接关闭取消此工作 |
| `G16-APPROVAL` | 失去控制器将取消其未答复的相互作用；后无附件审批失败时拒绝操作；旧的令牌无法用新的控制器回答 |
| `G16-REATTACH` | 新 connection/attachment 代次和新鲜 membership/snapshot/cursor 障碍物取代旧的本地视图；没有未来，请求，决策或事件被默认回放 |
| `G16-BOUNDS` | 连接，认证，应用程序操作，Session，帧，队列和关闭边框仍然可以通过反复断开执行 |
| `G16-STOP` | 显式停止应用时，先停止准入，完成保留任务和 Product 资源的清理，最后释放 G13。清理失败不得报告为正常关闭。|
| `G16-RECOVERY` | 新进程回收 cwd/home 会话，稳定 mux/member 标识与新凭据和附着；过期端点状态授权项无进程决定权 |
| `G16-CLIENT` | 安装服务端和交互式终端客户端支持 create/list/attach/detach/close 和通过 AppClient 的安全控制 |
| `G16-EVIDENCE` | 确定性测试，真 processes/terminals，安装的车轮和非滑动的 Linux/macOS/Windows 断层关卡证明了完整的配置 |

不在范围内的事项：公-network/HTTP/WebSocket 端点，多用户借用，只读观察者或收购，数个写入方到一个 mux，进程死后实时执行回放，自动变更重试，服务安装，自动守护进程启动，新 Hosting 服务控制器，实时嵌入式 Session 迁移，遗留会话记录采用，图像上传或默认路由激活。一个端点接纳一个 Product ID；它不是跨产品 mux。

G15 的完整启动器和可恢复 Session 选择器仍处于设计阶段。G16 执行共享的托管 Shell 及其独立连接的 Product 入口，而不是附加的启动器生命周期。现有 mux/member 选择、明确范围的成员 creation/resume 和自动 G13 恢复也包括在内；没有 G15 新的 API，则不声明全球可收回的 Session 发现 UI。

## 逻辑环境与物理环境

逻辑边界：经认证的本地客户端接收一个应用扫描的能力和一个独立拥有的逻辑客户端作用域。Mux 控制器决定权由该作用域内部的 AppService 授予。Product 策略和规范 Session 负责方在实际效果上仍为权威，存储。

物理装配(对角表示 constructs/binds )：

```text
explicit foreground server / external supervisor
  Product command constructs G13 application
  optional AppHost local edge binds:
    AppServer local listener + per-connection semantic scope factory
    AppService application admission + Product Session binding

client Product command
  reads one explicitly admitted local connection record
  authenticates AppServer local client
  binds borrowed AppClient into Harnesstui hosted shell

client EOF -> that connection/scope settles
application stop -> all connections/scopes/work/Product owners settle -> G13 lease
```

服务端独立启动。它不是 TUI-owned G15 子项的产物，它的退出会终止应用。此配置不需要 Hosting 服务依赖；外部主管可拥有进程连续性。

## 构成部分发现和分配

| 候选项函数 | 完善/初级负责方 | 协作者 | 明确的非负责方 |
| --- | --- | --- | --- |
| 本地监听器，凭据记录和认证数据 | 保留一个 AppServer 本地连接组件 | 私有原生文件系统适配器，现有分帧 | Hosting、Product Session、AppService |
| 绑定到连接的 mux 控制权及已受理工作的生命周期 | 保留一个可选的 AppService 客户端作用域组件 | 现有 mux 注册表和 Product 端口 | 套接字、传输和 UI |
| 控制器绑定的交互无效 | 扩展 AppService Session 职责归属 | Product 的现有审批决定端口 | 传输、UI 持久化 |
| 合计 start/stop 顺序 | 保持可选 AppHost 本地部署边 | 注入的监听器与 G13 应用 | 监听器内部，Product 实现 |
| 信任的 executable/configuration 并安装了 CLI | 保留 Product 外部装配 | 已存在的真 Session 工厂和作用域目录 | 通用 AppServer 与 UI |
| 托管终端经验 | reuse/extend G15 Harnesstui Shell 边界 | AppClient 与通用 TUI | 进程负责方、文件系统发现 |

认证和凭据文件是传输信任边界，而不是通用的敏感信息——管理子系统。保留操作属于应用程序协调，而非连接中的已分离的任务池。原生私有文件辅助函数仍留在本地端点资源负责方内；不允许在 Hosting 的私有 Win32 实现上使用依赖。

## 本地 Endpoint 决策

Linux、macOS 和 Windows 统一使用明确限定为本机回环的 TCP 配置。在操作系统分配的端口上绑定 IPv4 字面地址 `127.0.0.1`。不支持主机名解析、通配地址、调用方指定远端地址、代理、备用地址回退、端口共享或公开监听。端点记录包含实际端口和随机生成的应用实例标识。不得将浏览器 HTTP 请求解释为此处的二进制认证协议。

考虑的替代品：Unix 套接字加 Windows 命名的管道提供原生本地地址，但需要两种不同的连接执行。TLS 在本地的初始化边界中增加了证书 provisioning/rotation。也不作为后期的适配器禁止，但 G16 选择了带有可信赖的本地内核的经明确认证的回路配置，而不是网络安全或保密声明。同账户恶意代码，管理员访问，内核妥协和故意端口转发都在本信任边界之外。凭据对其他普通账户的保密仍然是强制性的；单是回转就不是认证。

保留了现有的 stdlib 仅限 AppServer 边界。只有精确的本地端点适配器才能打开套接字；没有用于连接的通用权限，编解码器或语义适配器到创建子进程，发现产品或访问 Hosting。

### 凭据记录与发布

外的 Product 装配供应一个不可变规范运行时根目录和端点名称。默认投放属于现有的 PlatformPaths 决定权；明示的 Product 命令可以允许一次运行时根目录的覆写。当前的开发命令需要这一功能和现有的父目录；它没有引入秒默认路径解析器或发现。AppServer 记录负责方只衍生出狭小的子项。它从不读回家，cwd 或环境了。没有记录字段选择可执行文件代码，一个 Session 根目录或一个 Product 工厂。

负责方在更改命名的记录之前获得一个 OS-released 锁。锁 inode 是稳定的，在释放上没有脱钩。过期记录或 PID 不是权限信号的进程。竞争的进程使用另一个 G13 存储，但同样的端点仍然无法在实时预定上发布。

严格按模式编码的记录最多为 8 KiB，包含模式及配置、应用标识、随机实例 ID、本地端口号、32 字节随机密钥和长度受限的公开作用域与能力信息。PID 是可选诊断数据，绝不能作为控制权限的依据。记录不得写入日志，也不得由 inspect 或 help 输出。密钥等敏感信息不通过 argv、继承的环境变量、Session 元数据或子工具传递。

POSIX 创建需要负责方只 directories/files，当前负责方和稳定的正则无跟踪对象；符号链接和多个硬链接被拒绝。Windows 创建时提供一个限于当前用户和 SYSTEM 创建时的受保护的非 null DACL，并在读取或替换前在打开的句柄上检查 owner/DACL/reparse/identity。`chmod(0600)` 不是 Windows 安全证明。原生校验必须拒绝 permissive/absent DACLs。

以原子方式发布完整的记录前恢复 G13 并绑定监听器。只有当完整的准备的状态存在时，才能启动准入。启动失败关闭监听器并保留。停用只删除该实例拥有的确切记录；从不删除替换的记录。重新开始旋转实例和键。旧的凭据即使 OS 重新使用其端口也无法认证新的进程。

### 认证与帧

独立的协议配置 `local-detachable/v1` 承载 `loushang.app/v1` 的语义操作，不能协商降级到 `foreground-stdio/v1`。服务端和客户端各自生成全新的 32 字节随机数，使用不同的角色标签，通过 HMAC-SHA256 完成质询和证明。认证记录必须以无歧义的形式绑定协议配置、应用和实例标识及双方随机数。对固定长度的证明使用常数时间比较，密钥本身绝不通过连接传输。

在相互认证完成前，不得录用语义作用域或请求。无早期数据。拒绝未知字段，大小无效，角色反射，重用证明，错误的键，过期实例和不支持的版本，并有一个编辑的认证失败。新的连接获得新的衍生方向特定键和序列计数器；没有一项是坚持不变的。

认证交换包含三个带长度前缀且严格校验字段的 JSON 对象，分别为服务端质询（`profile`、`protocol`、`instance`、`server_nonce`）、客户端证明（`client_nonce`、`proof`）和服务端证明（`proof`）。随机数和证明都必须恰好为 64 个小写十六进制字符。实例标识必须与已准入记录中的 32 个小写十六进制字符完全相同。不接受可选字段或未知字段。认证记录依次拼接以 NUL 分隔的固定 ASCII 配置与协议标签、规范化公开记录（除密钥外的全部字段）的 32 字节 SHA-256 摘要、服务端和客户端随机数字节。双方分别采用 `client` 和 `server` 角色，证明按 HMAC(key, role + NUL + transcript) 计算。两个传输方向的密钥则分别使用 `c2s` 和 `s2c` 角色标签。

认证之后，第一个认证的帧精确选择 `app` 或 `stop`。app 路径创建了语义作用域，并在任何 AppClient 请求之前使用本地的配置 hello。停站路径是单独的限值管理交换机，从未在 AppClient 上额外反映方法。也不能在准入之后降级或切换模式。凭据值不包括在 repr，异常，日志和帮助输出以及协议消息中。

已认证的帧使用 HMAC 绑定方向、序列号和载荷。应用载荷上限仍为 1 MiB，额外只允许固定的 40 字节序列号和标签封装。分配内存前检查外层长度，解析业务语义前验证 MAC 和序列号是否单调递增。该协议不提供加密保证。G14 原有的分帧和消息上限保持不变，新封装不得削弱默认限制。认证帧依次包含 8 字节大端无符号序列号、32 字节标签和未经修改的业务载荷。每个方向的序列号都从 1 开始，不允许回绕。标签使用对应方向的密钥覆盖序列号和载荷。每条流由唯一写入方串行分配序列号并写入完整帧，防止顺序错乱。

## 语义客户端范围与验收

AppHost 仅在认证之后询问一个拥有的客户端作用域的即时应用程序。AppServer 通过注入的工厂接收其 AppClient 和关闭端口；它既不导入，也不是构造 AppService。AppService 拥有逻辑的作用域，不透明标识，附着的穆克斯并保留操作预算。传输连接 IDs 从未成为用户提供的决定权。

所有选择器都由 AppService 内部按规范解析。通过认证的应用客户端可列举和读取 mux 元数据。变更成员关系或关闭 mux 必须持有相应作用域的控制器租约。尝试附着到已有控制方的 mux 时返回 `AlreadyAttached`，不改变其代次。同一作用域可显式刷新自身的附着屏障。替换是原子的，中间不留下可被接管的空档。即使格式正确、代次有效，其他作用域的令牌也不授予读取事件、获取快照、执行变更或审批的权限。在共享错误集合和模式中加入固定错误值 `already_attached`，不得复用 `already_exists` 或静默接管 mux。G14 默认不返回这一部署专用错误。

准入是应用程序验证当前决定权的线性化点，在它的第一个 Product 副作用之前保留限定容量并发布一个拥有的操作。Work 尚未受理的，以作用域损失驳回。一旦获准，连接取消只取消交付服务员；应用程序保留并遵守操作，直到完成或明确 application/member 站。在未知结果后，没有自动重试或完全一次性声明。G13 创建标识保留其现有的有限幂等性保证，而不是通用的 RPC 回放日志。

`start_turn` Ack 保持其现有的完成意义；已取消的服务员不会收到发明的 acceptance/completion Ack。在调用等待的同时，snapshot/events 曝光运行状态。新连接调和了状态而不是重试丢失的请求。每 Session 只允许一个活动开始；其他则开始忙于返回，而不是积累隐藏的队列。接受的结构变更还保留 commit/cleanup 职责归属断开；在其作用域关闭后完成的附件必须重新开垦，而不公布给那个死去的作用域。

## 分离、审批与重新附着

逻辑分离和 EOF 都会使该作用域受影响代次的控制权失效，但不会中断已经受理的普通任务。AppService 先使旧权限失效，并登记必须收尾的交互，随后才释放为 mux 控制器预留的名额。操作被取消后清理职责仍然有效。

一个交互在发布时属于在场的控制器代次，而不管哪个客户端后来碰巧是最新的。关于控制损失，通过现有的 Product 决策端口拒绝进行未经答复的相互作用。请求的审批没有控制器的，也被驳回；它不能创建一个没有限制的停靠服务员，也不能隐含地执行。不转让旧题或审批到新控制器。决策在损失结束前已获准；断开不会回滚授权的副作用。

调用 Product 的决策或清理端口时不持有应用锁。若拒绝待处理交互的操作失败，应用必须将其记为有界的待清理事项，继续阻止不安全的控制权再授予，不得吞掉错误并报告成功。工具被拒绝后如何影响尚在运行的轮次由 Product 决定。关闭作用域时，将耗时较短的附着初始化和交互清理与已受理的长轮次分开处理。只有前者可延迟控制权释放。若重新附着必须等待已分离的轮次结束，就失去了此模式的意义。迟到的附着结果必须且只能补偿一次，不能留下无主控制器。替换代次时还要拒绝旧代次未答复的交互，不得将其转给刷新后的 UI。

Reattach 获得一个新的逻辑 scope/attachment 代次和现有的成员关系修订版本加每个成员 snapshot/cursor 屏障。UI 仅适用于代次，在成员仍然存在时保留成员标识未提交的本地草稿。游标缺口需要一个新的快照，而非猜测的事件。支持明确重联动作；自动命令回放不是。重复重联无法绕过全球容量或泄露附着。

## 资源上限与整个应用的停止

默认最多接纳 8 条已认证连接，应用模式最多占 7 条，另为停止操作保留 1 条。还允许 8 个正在协商的连接尝试，认证与首个已认证模式帧共用这部分待处理额度。可保留 32 个普通应用操作，另为控制和收尾预留 8 个。上限为 32 个 mux、64 个存活的 Session、128 个已生效或正在初始化的附着。每条连接沿用 G14 的 16 个普通槽位和 4 个控制槽位。认证帧最大为 2 KiB，共用一个 5 秒截止时间。公开记录另设 8 KiB 上限。

每条流都设置有界的 asyncio 读写水位线。应用载荷在分配缓冲区前检查大小。认证失败或准入已满时，只关闭对应的对端连接。普通操作不得占用为中断、拒绝和停止预留的容量。已分离的工作在实际收尾前仍占用应用容量，对端退出不会释放该容量。监听器的同步接入回调先预留容量，再调度认证协程。拒绝连接时直接关闭对端，避免形成无界任务队列。从认证转入就绪状态时，原子地释放和预留对应计数。待清理资源在实际负责方完成收尾前继续占用容量，断开连接后不得重新创建计数器来重置上限。双向认证完成后，模式帧另有最多 5 秒的时限。通过准入前，该帧不授予任何业务作用域。这样仍只需跟踪 16 个对端管理对象，并保证普通客户端槽位全满时也能停止应用。

停止应用共用一个按单调时钟计时的 30 秒时限。先禁止监听器和所有逻辑作用域接收新操作，再结束投递等待、撤销交互、中断并等待保留的执行任务结束、关闭 Session 和 Product 管理组件，最后释放 G13 应用租约。可选的 AppHost 集成层负责这一顺序。若前置清理失败，不得声称已按顺序成功释放租约。若致命错误要求在限定时间内结束进程，应保留可重试的清理对象并以非零状态退出。只有外部监督器负责强制终止进程。绝不能根据记录中的 PID 直接终止进程。

一个经过认证的本地控制请求可以通过 AppClient 的 Session API 以外的注入 AppHost 回调停止请求应用。其响应表示 `stop_requested`，而不是 `cleanup_completed`；响应在开始连接资源释放前写入截止时间中的尝试。一旦停止被承认，一个失败的响应写法不会丢弃停止请求。它的单飞负责方在写入之前发布，不能通过请求它的连接等待自己。CLI 报告确认与实际进程退出分开。普通的客户端拆解器从不引用回调停止。

## Product 与终端集成

加入一个装有 `serve`，`list`，`create`，`attach`，`close` 和 `stop` 动作的明确安装的 `loushang-mux` 命令。现有安装的命令保留了目标及行为。`serve` 需要被接纳的工作区，应用和 Session 根目录，构建真实的 Coding 会话，并且仍然是前身进程。客户端得到一个明确的端点记录选择器；没有添加守护进程自动发现，自动启动或安装。来源入口为 `coding/cli/mux.py`。Harness CLI 句柄保留 Git 工作区至 `harness/cli/git_workspaces.py`。Coding 将该工作流程绑定在 `loushang workspace` 及其 Product 状态目录在 `coding/cli/application.py` 中。

客户端可以 create/list 命名为 muxes，并附加 Harnesstui 托管 Shell。Shell 支持范围成员 creation/resume，局部窗口导航，草稿，流化输出，审批，中断和拆解。Close 是单独确认的破坏意图，影响选定的 mux/member，而不是退出的同义词。应用程序连接键赋予了本地管理决定权，所以 `stop` 需要一个明确的命令，而不是 UI 断开的回退。

重新使用 G15 UI 边界和界限。G15 库存必须计划 shell/client 文件 G16 实际执行的记录，同时保留其未使用的附件启动器和发现扩展作为明显的缺口。完全 G15 实现或嵌入式功能等值的声明不从这种再利用中遵循。

## 依赖、决策与资源职责归属

预选的依赖(目前尚未执行导入 )：

```text
appserver local adapter -> AppServer framing/auth/client ports + stdlib
appservice client scope -> AppService runtime/ports + AppServer values
apphost local edge -> AppHost continuity/application + AppServer local ports
Product server/client command -> admitted Product composition + optional edges
harnesstui hosted shell -> AppClient/values + shared Harnesstui/TUI

AppServer -/-> AppService / AppHost / Hosting / Product / UI
AppService -/-> transport / AppHost / Hosting / Product / UI
AppHost core -/-> local transport adapter / Product / UI
Hosting -/-> application or protocol semantics
```

此父级级决策接受新的可选部署边界，而不是对标准库只使用 AppServer 或产品无关 Harness 的放松。局部边缘可通过明确的端口使用一个应用程序拥有的作用域工厂；它不能从 AppHost 中提取私有的 AppService 字段。

| 资源 | 单曲负责方 | 生命周期/ 地点 |
| --- | --- | --- |
| 端点 record/key/reservation | AppServer 本地资源负责方 | 注入的运行时子项; 精确实例发布/停用 |
| 套接字、认证用一次性随机数、帧队列 | AppServer 连接负责方 | 单个连接 |
| 逻辑作用域，控制器，邮箱 | AppService | 附着/控制生命周期 |
| 已接受的操作和待清理事项 | AppService 应用负责方 | 收尾，独立，客户端实际数 |
| Session execution/transcript/assets | Product/Harness 负责方 | 规范 Session 生命周期 |
| 应用记录与写入方租约 | 现有 G13 负责方 | 应用程序 recovery/shutdown，租约最后一个 |
| 草案和终态 | Harnesstui/TUI | 客户端运行、私有与有界 |
| 诊断信息 | 已存在的 producer/sink | 定界可观测性保留，永远不要协议敏感信息 |

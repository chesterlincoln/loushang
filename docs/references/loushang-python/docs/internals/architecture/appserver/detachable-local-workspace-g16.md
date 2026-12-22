# G16 · 支持断开和重连的本地托管工作区

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/detachable-local-workspace-g16.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md)（机器辅助翻译）

## 结果、要求与范围之外

一个明确运行的本地应用程序宿主几个命名的 muxes 和 real Product 会话。两个终端客户端可以控制不同的黏液。关闭一个终端只释放其控制决定权；已接受的执行继续适用负责方程序。新连接通过新鲜的快照屏障连接。重新启动应用程序恢复了 G13 所期望的状态和规范 Session 历史，而不是进行中的执行。

| ID | 验收条件 |
| --- | --- |
| `G16-LOCAL-AUTH` | 仅可使用本地端点字面；wrong/stale 凭据，回放，反射和未认证的操作在语义准入之前失败 |
| `G16-PRIVATE-RECORD` | 凭据是从创建开始的私有，精确的根目录，有界限的，不跟随的和实例栅栏的；不安全 POSIX 模式或 Windows DACLs 失败时拒绝操作 |
| `G16-PROFILE` | 可分解的谈判不同于前台-stdio/v1；既非配置无声变更对方的 EOF 或 Ack 契约 |
| `G16-MULTI-MUX` | 一个应用程序拥有多个名称和并发会话；独立客户端不另加应用控制不同的黏液进程 |
| `G16-CONTROLLER` | 只有一个客户端作用域控制着一个黏液；另外一个客户端得到 AlreadyAttached；每个变更都有范围，不只是轮次操作 |
| `G16-ACCEPTED-WORK` | 应用程序的准入点传输接受了连接的取消生命周期的工作；没有连接关闭取消此工作 |
| `G16-APPROVAL` | 失去控制器将取消其未答复的相互作用；后无附件审批失败时拒绝操作；旧的令牌无法用新的控制器回答 |
| `G16-REATTACH` | 新 connection/attachment 代次和新鲜 membership/snapshot/cursor 障碍物取代旧的本地视图；没有未来，请求，决策或事件被默认回放 |
| `G16-BOUNDS` | 连接，认证，应用程序操作，Session，帧，队列和关闭边框仍然可以通过反复断开执行 |
| `G16-STOP` | 明确应用停止隔离标记准入，结算保留 work/Product 负责方，最后释放 G13；失败的清理未报告为 clean 关闭 |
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
| 本地监听器，凭据记录和认证数据 | 保留一个 AppServer 本地连接组件 | 私有原生文件系统适配器，现有分帧 | Hosting、 Product Session、 AppService |
| 连接绑定的黏液控制和接受工作生命周期 | 保留一个可选的 AppService 客户端作用域组件 | 已存在的 mux 注册表和 Product 端口 | 套接字，传输和 UI |
| 控制器绑定的交互无效 | 扩展 AppService Session 职责归属 | Product 的现有审批决定端口 | 传输、UI 持久化 |
| 合计 start/stop 顺序 | 保持可选 AppHost 本地部署边 | 注入的监听器与 G13 应用 | 监听器内部，Product 实现 |
| 信任的 executable/configuration 并安装了 CLI | 保留 Product 外部装配 | 已存在的真 Session 工厂和作用域目录 | 通用 AppServer 与 UI |
| 托管终端经验 | reuse/extend G15 Harnesstui Shell 边界 | AppClient 与通用 TUI | 进程负责方、文件系统发现 |

认证和凭据文件是传输信任边界，而不是通用的敏感信息——管理子系统。保留操作属于应用程序协调，而非连接中的已分离的任务池。原生私有文件辅助函数仍留在本地端点资源负责方内；不允许在 Hosting 的私有 Win32 实现上使用依赖。

## 本地 Endpoint 决策

在 Linux，macOS 和 Windows 上选择一个明确的回回回转的 TCP 配置。将 IPv4 升 `127.0.0.1` 装在 OS-assigned 端口上。不支持主机名解析，通配符，由调用方选择的远程地址，代理地址，替代地址回退，端口共享或公用监听器。端点记录包含实际端口和一个随机应用程序实例标识。浏览器 HTTP 请求无法解释为二进制文件认证的配置。

考虑的替代品：Unix 套接字加 Windows 命名的管道提供原生本地地址，但需要两种不同的连接执行。TLS 在本地的初始化边界中增加了证书 provisioning/rotation。也不作为后期的适配器禁止，但 G16 选择了带有可信赖的本地内核的经明确认证的回路配置，而不是网络安全或保密声明。同账户恶意代码，管理员访问，内核妥协和故意端口转发都在本信任边界之外。凭据对其他普通账户的保密仍然是强制性的；单是回转就不是认证。

保留了现有的 stdlib 仅限 AppServer 边界。只有精确的本地端点适配器才能打开套接字；没有用于连接的通用权限，编解码器或语义适配器到创建子进程，发现产品或访问 Hosting。

### 凭据记录与发布

外的 Product 装配供应一个不可变规范运行时根目录和端点名称。默认投放属于现有的 PlatformPaths 决定权；明示的 Product 命令可以允许一次运行时根目录的覆写。当前的开发命令需要这一功能和现有的父目录；它没有引入秒默认路径解析器或发现。AppServer 记录负责方只衍生出狭小的子项。它从不读回家，cwd 或环境了。没有记录字段选择可执行文件代码，一个 Session 根目录或一个 Product 工厂。

负责方在更改命名的记录之前获得一个 OS-released 锁。锁 inode 是稳定的，在释放上没有脱钩。过期记录或 PID 不是权限信号的进程。竞争的进程使用另一个 G13 存储，但同样的端点仍然无法在实时预定上发布。

严格的记录最多为 8 KiB，包含 schema/profile，应用程序标识，随机实例 ID，数字本地端口，一个 32 - 字节随机键和限定的公 scope/capability 事实。PID 是可选的诊断数据，从不决定权。记录不由 inspect/help 登录或打印。敏感信息不通过 argv，继承的环境，Session 元数据或子项工具传递。

POSIX 创建需要负责方只 directories/files，当前负责方和稳定的正则无跟踪对象；符号链接和多个硬链接被拒绝。Windows 创建时提供一个限于当前用户和 SYSTEM 创建时的受保护的非 null DACL，并在读取或替换前在打开的句柄上检查 owner/DACL/reparse/identity。`chmod(0600)` 不是 Windows 安全证明。原生校验必须拒绝 permissive/absent DACLs。

以原子方式发布完整的记录前恢复 G13 并绑定监听器。只有当完整的准备的状态存在时，才能启动准入。启动失败关闭监听器并保留。停用只删除该实例拥有的确切记录；从不删除替换的记录。重新开始旋转实例和键。旧的凭据即使 OS 重新使用其端口也无法认证新的进程。

### 认证与帧

不同的配置是 `local-detachable/v1`，携带 `loushang.app/v1` 语义操作。它不能谈判到 `foreground-stdio/v1`。使用新鲜的 32 - 字节 server/client unces 和 HMAC-SHA256 challenge/proof，并带有不同的角色标签和清晰的会话记录绑定配置，application/instance 标识和两个 unces。用常时比较来验证固定大小的证明。键本身从未跨越连接。

在相互认证完成前，不得录用语义作用域或请求。无早期数据。拒绝未知字段，大小无效，角色反射，重用证明，错误的键，过期实例和不支持的版本，并有一个编辑的认证失败。新的连接获得新的衍生方向特定键和序列计数器；没有一项是坚持不变的。

认证交换由三个严格，长度前缀的 JSON 对象组成：服务端挑战(`profile`，`protocol`，`instance`，`server_nonce`)，客户端证明(`client_nonce`，`proof`)和服务端证明(`proof`)。Nonces 和证明完全就是 64 小写十六进制字符。实例标识是被接纳的记录中准确的 32 - 特征小写十六进制值。不接受可选或未知的字段。会话记录是 NUL，32 - 字节 SHA-256 摘要在规范公共记录(除键外的所有字段)中分离的固定 ASCII 配置和协议标签，然后是服务端和客户端非 ce 字节。证明是 HMAC(键，角色+NUL+会话记录)，用于鲜明的 `client` 和 `server` 角色。方向键则使用截然不同的 `c2s` 和 `s2c` 角色标签代替。

认证之后，第一个认证的帧精确选择 `app` 或 `stop`。app 路径创建了语义作用域，并在任何 AppClient 请求之前使用本地的配置 hello。停站路径是单独的限值管理交换机，从未在 AppClient 上额外反映方法。也不能在准入之后降级或切换模式。凭据值不包括在 repr，异常，日志和帮助输出以及协议消息中。

经认证的帧用 HMAC 绑定方向，顺序和载荷。申请载荷的上限为 1 MiB；单独的固定 40 - 字节 sequence/tag 消息封装是唯一额外的帧津贴。在分配前检查外长，MAC 和单调增序在语义解码前。没有加密要求。现有的 G14 分帧和消息限额保持不变；新的消息封装无法削弱它的默认值。经认证的消息封装是无符号的 8 - 字节大-endian 序列，32 - 字节标签和不变的语义载荷。顺序从每个方向一个开始，不能包扎。标签覆盖序列，载荷则对应方向键。流使用一个写入方序列化负责方，因此序列分配和完整的帧写法不能重排。

## 语义客户端范围与验收

AppHost 仅在认证之后询问一个拥有的客户端作用域的即时应用程序。AppServer 通过注入的工厂接收其 AppClient 和关闭端口；它既不导入，也不是构造 AppService。AppService 拥有逻辑的作用域，不透明标识，附着的穆克斯并保留操作预算。传输连接 IDs 从未成为用户提供的决定权。

选择器在 AppService 内部解析。Listing/reading mux 元数据可供经认证的应用程序客户端使用。变换成员关系或关闭 mux 需要作用域的控制器租约。附加在已经控制的 mux 返回 `AlreadyAttached` 而不更改其代次。同一作用域可以明确刷新本身的附着屏障；替换为原子，不显示中间接管窗口。另一作用域的标志没有授予读物，快照，变更或审批权威，即使它本来是相当的成形的当代标志。将闭合的错误值 `already_attached` 加入共享的错误词汇和模式；不要超载 `already_exists`或静默地接管一个黏液。G14 没有开始在默认之前排放新的部署特有失败。

准入是应用程序验证当前决定权的线性化点，在它的第一个 Product 副作用之前保留限定容量并发布一个拥有的操作。Work 尚未受理的，以作用域损失驳回。一旦获准，连接取消只取消交付服务员；应用程序保留并遵守操作，直到完成或明确 application/member 站。在未知结果后，没有自动重试或完全一次性声明。G13 创建标识保留其现有的有限幂等性保证，而不是通用的 RPC 回放日志。

`start_turn` Ack 保持其现有的完成意义；已取消的服务员不会收到发明的 acceptance/completion Ack。在调用等待的同时，snapshot/events 曝光运行状态。新连接调和了状态而不是重试丢失的请求。每 Session 只允许一个活动开始；其他则开始忙于返回，而不是积累隐藏的队列。接受的结构变更还保留 commit/cleanup 职责归属断开；在其作用域关闭后完成的附件必须重新开垦，而不公布给那个死去的作用域。

## 分离、审批与重新附着

逻辑解析和 EOF 都隔离标记，作用域影响控制代次。他们不会打断普通工作。AppService 在将旧的决定权栅栏栅栏和注册所需的交互收尾后，才释放 mux 控制器保留。清理职责归属生存于取消中。

一个交互在发布时属于在场的控制器代次，而不管哪个客户端后来碰巧是最新的。关于控制损失，通过现有的 Product 决策端口拒绝进行未经答复的相互作用。请求的审批没有控制器的，也被驳回；它不能创建一个没有限制的停靠服务员，也不能隐含地执行。不转让旧题或审批到新控制器。决策在损失结束前已获准；断开不会回滚授权的副作用。

调用 Product decision/cleanup 端口时不持有锁应用程序。在拒绝前，失败成为受约束的申请清理债务，并维持不安全的控制再授权项的围栏；它不能被压制和称为成功。Product 拥有一个被否定的工具结果如何影响其仍然运行的轮次。作用域闭合将短附着 initialization/interaction 清理与长期接受的轮次分离。只有前者才能延迟控制器决定权的释放；等待已分离的轮次完成后再允许重接会击败这个配置。附着结果晚期得到一次补偿，不能离开控制器鬼魂。代次替换也否定了旧的未解的相互作用，而不是将其转移到刷新的 UI。

Reattach 获得一个新的逻辑 scope/attachment 代次和现有的成员关系修订版本加每个成员 snapshot/cursor 屏障。UI 仅适用于代次，在成员仍然存在时保留成员标识未提交的本地草稿。游标缺口需要一个新的快照，而非猜测的事件。支持明确重联动作；自动命令回放不是。重复重联无法绕过全球容量或泄露附着。

## 资源上限与整个应用的停止

默认值：8 被认可认证的连接，其中 7 最多在 app 模式中，一个槽位被预留停用；8 附加谈判尝试(认证和第一个认证的模式帧份额，待预算))；32 保留普通应用操作+8 保留 control/settlement 操作；32 muxes，64 live 会话，128 共 live/initializing 附着。每个连接保留 G14 的 16 普通加上 4 控制槽位。认证帧最多为 2 KiB，拥有一个 5-秒截止时间。公记录大小分别以 8 KiB 为界。

每个流都有 asyncio read/write 水印；应用程序载荷在缓冲区分配前是有限的。认证失败和全准入只关闭违法的同伴。普通容量不能消耗保留的 interrupt/denial/stop 路径。已分离的工作继续占用应用能力，直到实际解决，而不仅仅是在同行退出之前。监听器的同步在调度认证胸膛前接受回调的储备能力；被拒绝的对等器关闭时不分配一个无约束的任务队列。认证准备转移 releases/reserves 对应的计数器以原子方式。清理债务继续消耗能力，直到其实际负责方结算为止。没有每次断开的娱乐重排限制。模式帧在相互认证后最多5秒拥有自己的截止时间；它在准入前没有给予语义作用域。这一分配保留了原先的 16 跟踪对等负责方的总数，并在所有普通客户端槽位被占用时保留了停站路径的可用性。

应用停止有一个 30 - 秒单音节预算。隔离标记监听器和所有逻辑作用域，关闭交付服务员，取消交互，interrupt/join 保留执行，关闭 Sessions/Product 负责方，然后释放，G13 应用程序租约。可选的 AppHost 边缘拥有此命令。依赖失败防止了租约最后一次失败；需要保留可重试的负责方和退出非零，如果有限制的致命收尾。外部主管是硬进程终结负责方。永远不要终止一个 PID 从一个记录。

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

此父级级决策接受新的可选部署边界，而不是对标准库只使用 AppServer 或产品无关 Harness 的放松。局部边缘可通过明确的端口消耗一个应用程序拥有的作用域工厂；它不能从 AppHost 中提取私有的 AppService 字段。

| 资源 | 单曲负责方 | 生命周期/ 地点 |
| --- | --- | --- |
| 端点 record/key/reservation | AppServer 本地资源负责方 | 注入的运行时子项; 精确实例发布/停用 |
| 套接字，认证非 ce，帧队列 | AppServer 连接负责方 | 一个连接 |
| 逻辑作用域，控制器，邮箱 | AppService | 附着/控制生命周期 |
| 已接受的操作和清理债务 | AppService 应用负责方 | 收尾，独立，客户端实际数 |
| Session execution/transcript/assets | Product/Harness 负责方 | 规范 Session 生命周期 |
| 应用记录与写入方租约 | 现有 G13 负责方 | 应用程序 recovery/shutdown，租约最后一个 |
| 草案和终态 | Harnesstui/TUI | 客户端运行、私有与有界 |
| 诊断信息 | 已存在的 producer/sink | 定界可观测性保留，永远不要协议敏感信息 |

# G17 · 托管会话的发现、选择与启动

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/hosted-session-workflow-g17.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/hosted-session-workflow-g17.md)（机器辅助翻译）

## 系统与子系统边界

箭头表示依赖，而不是职责归属传输：

```text
Coding client composition -> AppHost optional launcher + Harnesstui shell
AppHost launcher -> Hosting public process/preparation + AppServer byte/client
Harnesstui -> AppClient + optional SessionDiscoveryClient + generic TUI
AppService -> AppServer values + injected Product discovery/resolver ports
Coding server composition -> canonical catalog + resolver + AppHost application

AppServer -/-> Hosting / AppService / AppHost / Product / UI
AppService -/-> transport / AppHost / Hosting / Product / UI
Harnesstui -/-> Hosting / AppHost / Product / AppService / filesystem discovery
AppHost core -/-> optional launcher / Product / UI
```

| 职责 | 单曲负责方 | 协作者/非负责方 |
| --- | --- | --- |
| 执行工作区、Session 根目录、executable/environment 准入 | Product 外侧装配 | 从未由传输输入或 UI 选择 |
| 规范发现和兼容性分类 | 现有 Product Session 目录 | Harness 绑定会话记录的用品读作；无新索引 |
| 发现快照，标记和客户端生命周期 | AppService | 注入的 Product 读取端口; 不解析路径 |
| request/response 编解码器和谈判能力强制执行 | AppServer | 值和仅借入的语义端口 |
| 选择器状态，作用域标签，安全渲染和动作意图 | Harnesstui | 接收无路径作用域和借入的能力 |
| 前台发出 -- -- 尝试和收尾职责归属 | 可选 AppHost 启动器 | Hosting 拥有进程机制；AppServer 拥有协议读取器 |
| 可拆卸应用程序生命周期和连续性 | 现有 G16/G13 负责方 | 断开既不是应用程序停止，也不是坚持轮次回放 |

无来源文件获得整个同级模块软件包导入豁免。A0.5 启动器得到 G15 接受的准确的可选导入；表面保持懒惰。

## G17.1 范围与发现契约

请求识别 Product，`SessionScopeV1` 和准确的被获准的作用域指纹，在 1.6中是页数限制. 64 和可选的不透明继续执行。`cwd` 和 `user_home` 保留现有的传输值。`global` 是被接纳的 `user_home` 根目录的 UI 别名，而不是全文件系统查询或与 cwd 的结合。用户明确切换作用域；客户端从未默默合并它们。作用域指纹和 Product 必须在任何目录 IO 之前匹配服务端被获准的事实。缺失的目录生成一个空的完整的结果；无法读取或无效的根目录生成一个已编辑的不可用的错误，而非空的成功。

`sessions/list` 返回一个无路径的候选项值的不可变页：规范 Session 标识(包括来源 scope/fingerprint)，有界标题，兼容性和可用性 enums。它还返回一个快照 ID，可选的继续执行和 `complete`，其含义是**基础发现扫描是详尽无遗的**，而不是这恰好是最后一页。因此，最后一页没有继续执行和 `complete=false`。UI 必须这么说。

只有可核查的规范标识成为可选行。不支持的兼容性保持可见但已禁用。不包含托管标识元数据的嵌入式会话记录旧版并不被默示采纳。畸形、模棱两可或无法核实的条目从未成为恢复目标；omitted/unavailable 证据必须保持为边框的 count/status，而不是原始文件名或异常文本。复制规范标识无法使用，无法复制到显然有效的决定权。每快照个单位的顺序为确定性；回退标题使用一个短的规范标识，而不是一个文件系统基名。

当 `complete=false`，所有观测到的候选项都有可用性 `unverified`，并且被禁用时：在扫描预算之外可能存在重复的标识，保留严格的解析器不能建立决定权。明确显示目录验证不完整。无 G17 路径绕过严格解析器使部分行可以选择。排出量用单独的精确度旗标定下限；未访问的目录尾巴未知，而非零省略条目。计算决不能意味着一个详尽的总数。

`HostedSessionDiscoveryPortV1` 是可选注射的 AppService 端口。它返回一个受限候选项快照(大多数为 256 候选项)，被接纳的作用域的完整性和遗漏事实；它不构造 Session 或保留第二个持久化索引。Product 将这个端口与其现有的目录绑定。现有的严格路由查询保持严格：发现决不能不慎使路由的规范扫描权威完成或创建。

Product 发现共享现有的 256 候选项 / 32 MiB 读取上限，所有信头浓缩都参与这些预算。不为标题添加完整的会话记录读数。受约束的同步目录 IO 在 UI 或协议事件循环中不得有运行。Product 改为操作在卸载时已明确保留任务职责归属：取消等待不能是释放的槽位或者允许替换 IO，而原工作进程仍为运行。冷缓存，超大小的目录，畸形头和并发会话记录变更是需要测试，而不是快速本地存储的假设。

发现只读使用非屏蔽共享锁获取；争议可见 unavailable/incomplete 证据。它决不能从背景线程调用当前阻塞的 `load_agent_transcript_header` 路径。每次扫描都有一个5秒的单调工作截止时间和一个合作停机旗，在 enumeration/read/lock 尝试之前和候选项之间检查。在扫描中不要使用重试的有争议锁。工作进程接受不可变接纳路径并返回不可变观测结果；它从未获得一个 asyncio 目录锁或更新实时路由缓存。保留工作进程完成句柄，而非取消的 asyncio 包装器，拥有槽位扫描机，直到实际完成。文件系统音响不能被强制停止进程内；在截止时间隔离标记发布时，保留任何实际的工作进程债务，如果工作进程无法在预算应用程序中结算，则报告清理不完整。现有的命令致命非零退出 / 父级收获语义仍然是最后的升级，而不是干净关闭的声明。不允许重叠替换工作进程。

### 快照生命周期和边界

- AppService 拥有一个发现视图的语义客户端。旧版进程内客户端有一个视图；每个 G16 客户端作用域都有自己的视图。无传输连接标识输入 AppService。
- 每客户端和快照最多2个作用域快照和 256 候选项；本地部署已有的八客户端上限也限制了总量。
- 每客户端次1次进行中发现扫描，应用范围为2次 Product 扫描。以 `operation_unavailable` 拒绝压力；发现使用普通的槽位，从未保留 interrupt/approval/stop 容量。
- 快照生命周期是单调时钟上的 60 秒。续作是不可理解的不透明控件，绑定服务器侧面给客户端，部署生成，作用域，快照和下个偏移。它们不是路径或可执行文件决定权。每个快照存储最多为 256 继续执行位置。
- 明确刷新只取代了作用域的快照。使用有效的游标读作幂等的；更改页面大小不会跳过候选项。错误客户端，错误作用域，过期，替换或先前的部署光标与 `snapshot_required` 明显失效；他们从不默默地重新开始计数。
- 客户端关闭隔离标记新查询，滴滴完成视图，防止后发布。在 Product 负责方发布前，Product 工作仍属所有并加入收尾应用程序；没有已分离的任务泄漏。

### 恢复需要单独准入

选择器轮次在现有明确的 `MuxMemberOpenV1` / `SessionOpenSpecV1` 意图中可用行；它不通过路径或给予新的决定权。Product 通过规范负责方重新解析当前候选项，验证 Product/continuity/Session/scope/compatibility，并使用现有的运行时 claim/fence。快照新鲜度并不是保证会话记录没有改变。普通的会话记录附加件不需要仅仅因为显示快照更老而被拒绝。

缺少选中的标识是 `not_found`；无效的作用域或当前无法读取，模棱两可或不兼容的候选项是 `session_unavailable`；过期浏览状态是 `snapshot_required`。错误仍然可以区分和编辑。缓存的活 Session 再利用不能绕过请求 identity/scope 校验。没有失败或丢失的打开响应自动重新提交。刷新 mux 成员关系是安全的观测结果，而不是重试权限。

在注入的 AppService 端口上加上一个精确的有类型的，闭合的 `HostedSessionResolutionErrorV1`，并带有 `missing`/`unavailable` 分类。只有完整，成功的规范查找才能产生 `missing`。AppService 映射了端口失败到 `not_found`/`session_unavailable` 的精确映射；未知的异常仍然无法编辑，取消被传播而不是重新分类。这显然只取代了有类型的失败当前囊括全解析器错误映射。安装的 Product 装配向解析器独立提供其准确的被获准的作用域集，无论发现是否启用；可选的发现重用相同的套件。解析器在计数前检查 Product/scope/指纹，包括直接标识 `/resume`，而不仅仅是在绑定租约建成后。没有发现的旧版库建设仍然支持，没有通过曝光可选的端口来暗示给予新的作用域决定权。

### 可选能力与传输兼容性

保持 `AppClientV1` 所需的结构接口不变。在 composition/connection 准入建立可用性之后，再添加一个单独的 `SessionDiscoveryClientV1` 契约，明确提供给 Shell。新的服务客户端可同时实施。一个缺席的 Product 发现端口是支持的旧版配置，并返回 `operation_unavailable` 而不产生效果。

预留字节准确 G14/G16 旧版问候：`foreground-stdio/v1` 和 `local-detachable/v1`。新的关闭的配置 `foreground-stdio-discovery/v1` 和 `local-detachable-discovery/v1` 在保持现有应用值版本和 ordinary/control 预算的同时，为额外的操作发布广告。编解码器识别不授予操作的配置：出局调用和入局分发都强制执行选定的配置。旧版配置在 Product 访问前拒绝发现。

G17 前台装配明确为被接纳的子项命令和启动器同时选择发现配置。现有的 `loushang-hosted` 调用没有选择保留其遗留的配置。G16 `serve --session-discovery` 是一种明确的选择；省略保留旧的记录和你好。其经私有认证的记录带有确切的可选能力 Tuple；记录摘要将能力绑在实时的实例上。新客户端既读新旧记录，又选择相应的闭合式问候。旧客户端拒绝 connection/mutation 之前的新选入记录；他们继续使用旧的服务端不变。没有回退重联，降级或重试效应后。

本地传输认证仍为 `local-detachable/v1`；发现配置是应用程序 Hello 扩展，不是新的密码。闭合的记录能力 Tuple 要么是现存的 Tuple，要么就是那确切的 Tuple+`session_discovery`。认证的记录摘要绑定了选中的 Tuple。

| 本地配置 | 记录配置 / 认证领域 | 语义 APP 你好 | STOP |
| --- | --- | --- | --- |
| 旧版/默认 | `local-detachable/v1` / 不变 | `local-detachable/v1` | 已有认证的 STOP/ACK，没有 APP Hello |
| 发现选入 | `local-detachable/v1`/ 不变；认证摘要中的新能力 | `local-detachable-discovery/v1` | 同为 STOP/ACK 和预留容量，无 APP Hello |

连接构建器从已验证的记录事实中获取其语义配置，绝不是环境客户端的标记。记录模式，challenge/MAC 会话记录和旧版序列化在发现省略时保持字节兼容。Capability/profile 篡改和交叉配置 APP 握手失败于 Product 分发之前；新建的选入 STOP 路径已独立覆盖。

所需矩阵：旧 client/legacy 服务端不变；新 client/legacy 服务端保留 text/mux 并禁用选择器；new/new 选入可选取器；旧客户端 / 新选入失败时拒绝操作；无支持能力的新客户端从未发送发现请求。未知字段，operation/profile 错配和更改的认证能力记录仍为错误。

## G17.2 选择器与交互

### 选择器的职责归属

一个序列查询跑者属于现有的 ShellActions 负责方。作用域变更和刷新合并为一个最新的待处理请求；他们不会发出相互竞争的扫描。免职隔离标记发布，不假称未偿借用查询已结算。Shell 关闭隔离标记发布，并在现有的绝对清理预算下加入跑者。

编辑器实例被 `(mux_space_id, member_id, session_id)` 保留，仅供现任成员使用(大多数为协议的 128)。Removed/replaced 标识被普鲁士和 Shell 关闭释放缓存。单 Reattachment/reordering 并不能清除编辑器历史。重新绑定输入使用新的公用 InputRouter，而不是写给它的私有目标。每个编辑器保留现有的 16 条目 undo/redo 界限和 20 条目剪切环；1 MiB 当前草稿汇总不是一个声明，所有编辑历史最多占用 1 MiB。

现存的 Shell 接收了借来的可选发现客户端。F3 不触碰输入编辑器而打开选择器；`/sessions <cwd|user_home|global>` 是额外的命令条目。Arrows/Enter 选择，逃逸解职，作用域切换和下-page/refresh 明确。采摘者请求是异步和代次被强制解除，作用域变更，刷新和 Shell 的关闭不能发布过期行或复活决定权。

打开模式保存每个成员输入编辑器的草稿，卷轴和本地选择。选择解决了稳定的标识行，从来没有一个过期位置指数。已禁用、不完整、空、过期和无法使用的状态可见。提交要求有一个明确的用户动作和现有的成员关系隔离标记。Scope/page/refresh 动作在模式内处理，而不是通过用另一个斜杠命令来覆写一个草稿。F3 路径保留了输入编辑器文本，游标，选择和撤销状态以及每个成员 draft/scroll。slash-命令提交保留现有的命令消费语义；它没有声称保留命令本身作为草案。并发 approvals/interrupt 和本地的窗口导航仍然反应灵敏；方式处理先于一般 Tab/window 导航。未信任的标题通过共享的终端控制消毒器和显示宽截断。

仍然支持现有的明确标识 `/resume`；省略标识可以打开选择器，而不是猜测最新的 Session。不支持的图像粘贴在 capture/read/persistence 之前仍然被拒绝。picker 和启动器既不添加附着存储，日志目录或 Global 缓存。

## G17.3 前台运行职责与入口

执行 G15 A0.5 设计，而不是 Hosting 的第二个版本。单独安装的 `loushang-hosted-tui` Product 命令承认了完整安装的可执行文件，Shell 无关的 argv，环境，执行工作区和精确的 Session /应用程序根目录。完整的子项条目由 Product 装配固定；没有 CLI factory/module 注入或 RPC 可执行文件选择。被接纳的 Python/installed 可执行文件不声称为密封的执行。

在 preparation/spawn 前发布一个 AppHost 发出尝试负责方。它保留了 Hosting 的进程租约，管适配器，绑定的 stderr 尾部，AppServer 客户端，启动和关闭的任务直到收尾。Shell 只借用语义学的客户端和无路径的作用域。启动的 30 - 第二位绝对预算包括导入和 G13 恢复；进程活着还没有准备好。只有在准备完毕和 MUX 附着之后才能使用终端，并且总是在每退出路径上恢复。

一个绝对 20 - 秒的关闭预算最多包括 10 秒的优雅 EOF，然后是 Hosting termination/reaping。取消本地动作服务员；定界逻辑解析失败从未阻止 EOF。在将 stdout 排水管交给进程负责方之前解决协议读取器，保持 stderr 排水管，尊重 Hosting 的 read/write 边界，包括四字节的帧头。一个写入方拥有一个帧的所有块。Graceful-cutoff 终止由同一发出负责方驱动，独立于拆解，EOF，阻塞 stdin 写入方，读取器或流的关闭时完成。一个卡住了优雅的步骤不能消耗 force/reap 阶段。如果协议读取器仍未完成，则首先终止并加入剩余的绝对预算；从来没有开始并发排水读取器。测试必须证明，即使写入部分帧时阻塞且读取器不响应取消，到达截止时间时仍会发出一次终止请求。并发关闭加入相同的操作；到期保留了精确的可重试的清理债务。强制退出不是干净的语义关闭。以后的重试可以授予新的预算；普通的重复无法进行。

外部 Product 命令使部署语义可见：前台退出结束其子项；本地拆卸使独立 application/accepted 工作活着。G16 stop 保留单独的显式命令。不引入自动背景，主管安装，孤立项采用或活动轮次回放。

### 唯一的收尾负责方

终端跑者接受一个可选的异步收尾回调。Product 装配将其绑定在发出负责方的接近处，发出通过一个 UI-detach 可调用对象而不导入 UI。Default/G16 调用方保留了现有的由 Shell 负责的清理。相同的所选的收尾策略也必须覆盖 `shell.start()` 失败：其当前的自动5秒闭合，然后是单独的启动器第22次闭合，将违反单预算。不删除独立库调用方的自动清理。

在等待任何清理之前，公布第一个解剖绑定，关闭任务，绝对截止时间和独立强制监视器。重复的关闭时加入相同的操作；它不能取代绑定分机或延长预算。明确的清理重试不得重传未知的逻辑解析器或重新启动已过期的优雅窗口；保留和再利用未决 termination/cleanup 任务。普通的子项退出避免强制终止。Startup/attach 失败，取消和终端条目失败必须达到这个相同的负责方，只要获得终端，收尾之前终端恢复。

尝试号发出在开始前采用专用 ProcessHostingPort，因此它的靠近甚至可以还原租约尚未返回的保留。由于没有出版的租约，立即出版并保留 host.close，而不是首先等待启动：Hosting 需要接近 cancel/reclaim 的未决保留。每个启动等待在检查关闭隔离标记前必须保留返回的资源，因此租约后期不能丢弃。它借用 LaunchPreparationPort，而不是共享准备服务的职责归属。只有在 RemoteAppClient.close 成功**且所保留的 startup/hello 任务已实际结算且无法再发布读取器**后，stdout 才转入原始排水。RemoteAppClient.start 在注册其响应读取器之前在调用方任务中执行 Hello IO，所以在取消耐用 hello 读数仍然拥有 stdout 时，接近就可以成功。关闭必须隔离标记延迟准备的发布同步，保留该启动任务并等待实际收尾之前的任何读取器移交。失败上保留职责归属，并在独立截断时终止，然后再次尝试收尾。任何私有读取器型实时检查或并发型排水管都不是可以接受的替代品。

可选的启动器取决于公用 Hosting 契约和 AppServer 客户端，分帧和协议类型。核心 AppHost 仍然是 Hosting 后端，产品，AppService 和 UI 的私用独立。

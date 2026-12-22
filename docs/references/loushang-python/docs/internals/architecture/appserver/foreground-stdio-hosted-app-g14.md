# G14 · 通过标准输入输出连接前台托管应用

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/foreground-stdio-hosted-app-g14.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appserver/foreground-stdio-hosted-app-g14.md)（机器辅助翻译）

## 系统上下文与职责

```text
client process                         foreground application process
Harnesstui Hosted Mux                   explicit Coding composition root
  -> AppClientV1                         -> canonical Coding Session factory
  -> StdioAppClientV1                    -> G13 recoverable AppHost application
  -> framed inherited pipes <-------->  -> AppServerConnectionV1
                                           -> injected AppClientV1
                                           -> AppService -> Product Session
```

`->` 表示依赖关系，不转移所有权。外层启动器管理子进程、管道端点和退出状态。AppServer 接收注入的字节 I/O 和语义端口，既不创建进程，也不构造 AppService。可选的 AppHost 集成层安排连接与应用的关闭顺序。继承标准流的集成组件打开已准备好的应用并创建字节传输通道。如果前台构造失败，它会保留已取得的部分资源以供清理。Coding 在移交之前解析可信的文件系统和配置输入。应用记录绝不能用于选择可执行代码或入口点。

明确的 stdio 和本地 Mux 命令共享 AppHost 进程退出路径。每个命令都供应自己的诊断标签和可报告的错误类型。进程跑者保留协议或命令输出的 stdout，在清理待决时退出。父级仍然拥有终止和回收。

继承的管对是权限边界：拥有权由父级授予。G14 没有网络监听器，也没有制造远程用户认证声明。所有消息仍然没有被信任的输入。

## 构成部分识别和分配

| 候选项函数 | 决策 / 最终负责方 | 已排除职责 |
| --- | --- | --- |
| 传输值，校验，结果变种 | 保留在 AppServer 协议中 | Session 实现、IO |
| 分帧，谈判，请求 IDs，分发限制 | 一个 AppServer 连接子系统 | munx 策略，恢复，进程监督 |
| 异步流和继承的 stdio 字节传输 | AppServer 传输适配器 | 语义分发、文件系统发现 |
| 应用程序收尾前连接 | 可选 AppHost 前台边缘 | 协议模式、Product 构建 |
| 设置，准确的存储作用域，真实的 Session 投影和审批 | Coding 外侧装配和绑定 | 通用服务端策略，重复 Session 存储 |
| 托管动作与呈现 | 使用 AppClient 已存在的 Harnesstui mux 子系统 | Product 导入、应用/进程职责归属 |

不需要新的顶级软件包。Hosting 仍然是未来启动器的可重复使用的 OS 机制；此前台入口并不仅仅通过 stdio 获取服务或守护进程语义。将字节传输从分发中分割，因为未来的套接字适配器绝不能重写语义客户端。

## 依赖契约

```text
appserver.connection -> appserver.client + appserver.protocol + stdlib
appserver.stdio -> appserver.connection byte ports + stdlib
appserver.remote_client -> appserver.client + protocol + byte ports
apphost foreground edge -> appserver.connection + apphost.application/continuity
apphost stdio integration -> apphost.foreground + appserver.stdio
Coding foreground command -> Coding bindings + AppHost stdio integration + exact-root store
Harnesstui Hosted Mux -> appserver.client + protocol

AppServer -/-> AppService / AppHost / Hosting / Harness / Coding / UI
AppHost core -/-> transport / Product / UI
AppService -/-> AppHost / transport / Product / UI
Hosting -/-> application semantics
```

现有的 A0.4 结构端口，嵌入式 Coding/TUI 入口，G12 和 G13 库激活契约保持不变。新的导入是精确的可选边加法，而不是整个父级软件包的豁免。

## 连接契约

### 传输与协商

每个帧都有一个四字节无符号的大 endian 字节长度，后面有一个 UTF-8 JSON 对象。载荷是非空的，最多为 1 MiB。在 allocating/reading 其正文之前拒绝0 或超大小长度；拒绝截断的 headers/bodies，无效的 UTF-8，重复的键，非无限数字，过多的巢穴，未知的 fields/operations 和不兼容的版本。编码遵守相同的限制。禁止行分裂，允许 JSON-RPC 扩展或腌制。

服务端在 G13 恢复和 Product 装配完成后才发送版本的 `foreground-stdio/v1` 准备好问候。客户端验证，并在请求前发送精确匹配的问候。这可以谈判连接配置以及现有的 `loushang.app/v1` 语义版本。你好，有一个有限的截止时间。对随后的操作来说，这不是一个健康承诺。

现有的类型化请求和响应仍定义协议语义。增加显式的 `attachment/read_events` 请求和有上限的事件批次结果，补齐与传输方式无关的 AppClient 接口。轮询返回的事件数可小于请求上限，也可为零。G14 不引入主动推送的事件流或第二个传输邮箱。AppService 仍负责判定附着方是否落后以及何时必须重新获取快照。

### 并发、顺序与上限

请求携带十进制正 IDs，严格在连接内增加，并绑定到 63 位。响应可能出现异常状态，并准确呼应一个被接纳的 ID。Repeated/decreasing IDs 是协议断层，而不是重试。客户端分配 ID，将其帧写在一个序列化区域。这使得保护常数空间不断重复。

普通操作最多并发 16 个，另预留 4 个控制槽位，用于中断、交互应答、分离和事件轮询。容量耗尽时安全返回不可用错误，不执行业务操作。长时间运行的提示词请求不得阻塞控制操作准入。响应写入期间仍占用准入名额。任务、待完成的 Future 和输出队列均须有上限。

一种写法序列化负责方可以防止间断帧。限制写入和收尾截止时间包括等待负责方，所以停止阅读的对等点不能无限期地维持应用程序的生命。一个连接断层关闭准入，用一个编辑的错误唤醒每个待发客户端调用。意外应用程序异常成为安全的无法使用的失败；原始异常文本，路径，凭据和堆栈跟踪从未输入协议 stdout。取消不自动重试。丢失的响应表示未知的变更结果，而非回滚的证据。

取消一个客户端等待不会静默取消远程变更。它的边界待定的槽位一直存在，直到匹配的响应或连接结束。中断是一个明确的语义操作。无法装配传输限制的 Snapshot/event 批次故障关闭；它们从未被静默截断，并被公认为是完整的。Transcript 投影必须约束其公众视图。

## 前台生命周期

```text
construct explicit owner -> acquire G13 lease -> admit current Product
  -> recover canonical Sessions -> publish complete application
  -> server ready -> peer hello -> concurrent interaction
  -> EOF / protocol fault / write failure / explicit close
  -> fence connection admission -> cancel and settle connection work
  -> G12 service/AppHost/Product settlement -> release G13 lease last
  -> close owned IO -> process exit status
```

EOF 在此配置中为终端，包括提示词期间的 EOF。调试一个 mux 不是 EOF，并且不停止应用程序。没有任何附件、飞行请求、审批或事件游标持续存在。关闭失败产生非零进程结果；不得声称清理或持久化变更已完成。职责归属在任何 recovery/IO 副作用之前发布，并在部分启动失败上保留。清理是受约束的，观察每个派生任务。原生阻断 stdio 适配器不能在 asyncio 的默认执行器中放出不可取消的读数，其关闭可以防止进程退出。

继承的 -stio 适配器是一种明确，单用途的进程生命周期声明。它从前台命令借用标准描述符，并最多使用两个守护进程 IO 工作进程，每个守护进程有一个单工队列。关闭隔离标记新的 IO 并唤醒异步服务员；已经锁定的原生 syscall 由对等的闭合或进程退出发布。没有声明，一个停靠的工作进程被加入。子进程退出关卡因此是职责归属证据的一部分，而不是可选的传输型冒烟测试。可重复使用的客户端管道使用单独的 asyncio 流适配器，并在它们的外启动器处保持 owned/reaped。

真正的父级关闭子项 stdin 到请求优雅的关闭，排水 stdout/stderr，等待一个限定的间隔，并可能在超时上终止自己的子项。AppServer 本身没有 terminate/kill 决定权。stdout 完全属于协议字节；diagnostics/help 在 IO 激活之前使用 stderr 或运行。Windows 二进制文件模式必须保存精确的字节。

`apphost.foreground.HostedForegroundRuntimeV1` 现在在准备的 G13 运行时上执行可选的连接应用前边缘，并注入 IO。先连接收尾隔离标记字节 IO；继承的描述符在外进程导出前仍为借出。失败或超时的清理为重试保留了相同的 owner/task，应用程序关闭不能超过未完成的连接工作。

## Coding 与 Harnesstui 集成

### 明确安装的命令

`loushang-hosted` 现在被安装为 `loushang.coding.cli.hosted:main`。需要 `--workspace`、`--application-root`、`--cwd-sessions` 和 `--home-sessions`；`--application-id` 默认值对 `coding.default`。这些是值得信赖的外部输入，而不是新的传输字段。三个存储根目录必须分开，不得重叠；工作区和应用程序根目录父级必须存在。G13 创建私用应用叶或拒绝不安全的现有权限。这第一个显式的配置不重定向已有的默认 Session 根目录，迁移遗留的会话记录或自动选择守护进程。

添加 `--describe` 返回无路径作用域指纹和 application/Product 标识不获取租约或写入文件。一个外置启动器可以使用这个描述来构建 `SessionOpenSpecV1`，而无需将 Coding 导入 Harnesstui。参数号发出在描述和实际发出时保持不变。stdio 模式需要管道，不是直接交互的终端 UI。

安装后的命令沿用 Product 的全局和项目设置路径、实际 Session 工厂、模型选择、工具接口和策略配置。它使用交互式审批，无法审批时默认拒绝，不会在无界面模式下一概放行。继承的 stdout 专用于协议帧。Python 的其他标准输出和诊断信息均转到 stderr。清理未完成时，进程以非零状态退出，不能报告 G13 收尾成功。在这条致命错误路径上，外层命令直接退出，避免进入 asyncio 最终取消阶段的无限等待。可复用库组件仍遵循原有的可重试关闭契约。

准入披针为这个进程识别一个已安装的导入的 Product/profile 代次。没有热置换路径，Worker 启动器，文件系统密封声明或新插件代次决定权。Model 响应和 Safe-工具注入是信任的仅库的测试扩展接口；已安装的 argv 不接受模型传输，模块或工厂名称。

首次完整的原生 Product 测试发现，AppHost 的静态准入要求把规范候选项事实定义为类属性，普通可变实例字段不符合要求。负责组件已满足这一约束，AppHost 的要求保持不变。原生测试分别验证已安装默认命令的帮助、启动和 EOF 行为，以及用模拟模型响应恢复真实 Product 的 cwd/home 会话。两者都复用现有的服务端、客户端、G13 运行时和 Harnesstui 控制器。启动器的就绪等待时限包含 Product 冷导入与恢复耗时。服务端的 hello 超时只在就绪后开始计时。

### Product 与客户端职责

新的安装前台命令是一个独特的路由；现有的 `loushang`，`loushang-tui`，SDK 和嵌入式行为保留默认。配置包括一个可信任的工作区，精确的应用连续性 root/key 和由 Product 负责的 cwd/user - home 规范 Session 作用域绑定。客户端作用域指纹和 Session IDs 是选择器，而不是路径或授权授权项。它们必须匹配获准的作用域事实；错配失败时拒绝操作。恢复调用与正常开机时的规范恢复路径相同。

制作绑定从声明的规范 Session 候选项中创建了真正的 Coding AgentSession，将公共 RuntimeEvents/snapshots 的映射标定为客户端值，拥有审批请求/响应关联，并通过现有的生命周期关闭 Session。G13 记录不取代其会话记录或回放的主动工作。Model，工具和凭据选择仍然为 Product 设置，从不任意的远程 factory/module 名称。

Harnesstui 现有的托管 Mux 配置接收传输 AppClient。它消耗快照，流化的投影，交互响应，并中断通过相同的控制器。它没有创建子进程的服务端或读 Product 状态。

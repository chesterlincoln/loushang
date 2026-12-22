# H2 · 平台进程能力与 Harness 兼容性

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/process-platform-h2.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/process-platform-h2.md)（机器辅助翻译）

## 设计目的

H2 轮次的假背 H1 负责方在不削弱其职责归属规则的情况下变成一个可本地使用的进程 Hosting 端口。它有三个可单独审查的片段：

| 切片块 | 交付 | 不交付 |
| --- | --- | --- |
| H2a | 准确的平台能力契约、后端选择规则、符合性库存和 Harness 迁移边界 | OS 调用，一个公共工厂或使用方激活 |
| H2b | 私有 POSIX 进程组和 Windows 任务对象后端，公共平台选择装配工厂和 real- 平台符合性关卡 | Harness 安全含义或负责方切换 |
| H2c | Harness 兼容性 request/lease/preparation 适配器和等价测试 | 默认激活，删除 Current 负责方或 Worker/H3 行为 |

H2 不执行继承的对端端点，子会话宿主，Worker 协议，restart/adoption，守护进程服务控制或 Product 就绪状态。

## 通用平台契约

H1 私有后端扩展接口仍然是唯一的进程机制依赖。H2b 将其扩展为精确的自有树收尾。后端必须规定：

1. 取消可回收的创建子进程与同步职责归属附着；
2. 明确 stdin/stdout/stderr 映射，无父级流继承；
3. 与根进程一起以原子方式创建了一棵私有树标识；
4. 先请求终止进程树，等待有限的宽限期，随后强制终止进程树、回收根进程，并在时限内完成所管辖进程树的清理；
5. 每一进程、树和流句柄中的幂等的闭合；与
6. 不可变边框 backend/capability 标识。

公众租约没有曝光进程 ID，进程组 ID，任务对象，原生句柄，后端对象或创建子进程注册机制。在剩余后代完成清理之前，可能观察到原始根退出，但主机容量在有界树收尾尝试和所有 preparation/handle 清理都收尾下来之前不会释放。一个失败的终极观测结果被报告为清理失败，从未被描述为证明拥有的树是空的。如果终止或最终句柄清理无法回收一棵潜在活树，则在其固定等待后关闭回报，但保留进程租约作为清理债务。宿主关闭不拆解后端或声明 a 关闭的状态，在平台条件变更之后的后期关闭重试则拆解相同的负责方。

在强制终止后，树观测结果得到一个最终的定界间隔。一个观测结果失败或一个内核保存的孤立项僵尸被报告为清理失败，服务员被取消。Hosting 从不永远等待一个无法标志的僵尸，但是它也没有将超时或句柄闭合转换成树空证明：租约和加入的准备仍然拥有，直到一个后来的受约束的重试获得这种证明。

拥有的树在由 Hosting 创建的进程组或 Job Object 中表示成员关系。Hosting 不是一个敌对的代码安全边界：一个 POSIX 子项被授权创建新的会话故意离开拥有的集团。在 Windows 上，H2 任务对象既不能明示，也不能静默地分离。

## H2a 平台能力清单

| 能力 | POSIX 后端 | Windows 后端 | 所需证据 |
| --- | --- | --- | --- |
| 最小平台 | 由 Python 支持的 POSIX 与 `setsid`/`killpg` | Windows 10 或 Windows 服务端 2016 及以后的 | 原生 CI 报告准确后端 ID |
| 原子树附着 | `start_new_session=True` 在执行前将根目录创建为进程组领导 | `PROC_THREAD_ATTRIBUTE_JOB_LIST` 在 `CreateProcessW` 期间指定一个未命名的任务对象 | 子项在成员关系存在之前无法执行 |
| 世系继承 | 后代留在进程组中，除非他们明确创建另一个 session/group | 后代继承工作对象；无法启用断开的旗帜 | 后代哨兵进程与根目录一起被回收 |
| 继承的句柄 | H2 进程专用创建子进程继承不增加描述符 | 只有明确的标准流句柄在 `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 中 | 子项中不存在无关的监视器 |
| 初步终止 | `SIGTERM` 准确到进程组 | 调用方之后的第一个 `TerminateJobObject` 由请求负责的语义停止 | 整个自有集接收操作 |
| 强杀 | `SIGKILL` 准确到进程组 | `TerminateJobObject` 与强 Hosting 退出码 | 无根目录专用回退 |
| 树收尾 | 限组存在观测结果 + 根目录 `wait()` | Job Object 活动进程数归零并等待根进程退出 | 在双方达成和解之前，仍收取费用 |
| 最终安全关闭 | 在关闭 asyncio 管道运输之前发出任何剩余组的信号 | `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`，然后关闭 job/process/pipe 句柄 | 多次接近无害，没有句柄旧版 |

Windows 没有相当于 POSIX `SIGTERM` 的通用信号。应用程序的语义优雅的停靠协议仍然在 Hosting 之上，由组件模型所固定。Hosting 终止开始后，Windows 任务对象操作均为机制级终止；的边界间隔仍然将初始请求与强制最终开垦分开。

## 后端选择与失败时拒绝操作规则

装配工厂只通过运行中的平台选择；调用方不能通过公共 API 注入或命名一个后端。

- `os.name == "posix"` 仅在 `setsid`/`killpg` 机制存在时才选择 POSIX 进程组后端。
- `os.name == "nt"` 仅在原子工作列表和准确的句柄列表 APIs 可用时才选择 Windows 工作对象后端。
- (a) 其他平台或构建时无所需 API 加高 `platform_unsupported`；每发出 OS 次拒绝(包括创造作业、设定限制或原子任务)仍可在租约发布之前提高 `spawn_failed`，且没有较弱的重试；
- 没有回退到根目录专用 `terminate`，根目录专用 `kill`，`taskkill`，Shell 执行，继承的环境句柄，TCP 或 stdout 发现。

后端选择和能力探测是机制事实。它们检查的不是 Product 配置，工作区，cwd 回退，用户家，PATH，凭据或 Sandbox 策略。

## POSIX 进程组算法

创建子进程使用 `asyncio.create_subprocess_exec`，其精确的 argv，cwd，完整环境，`start_new_session=True`，`close_fds=True`，所有3个标准流都有明确的 PIPE 或 DEVNULL 值。屏蔽的创建子进程任务在取消之后加入；如果 OS 创建成功，附着和完全回收在取消推广前完成。

根目录 PID 只保留在后端传输内部作为进程组标识符。信号只使用 `killpg`；`ProcessLookupError` 表示请求的组操作已经解决。其他错误被报告，从不引起根目录只产生回退。特别是，来自信号零的 `EPERM` 表示该组仍然存在；`EPERM` 从真实的 TERM/KILL 中留下租约的注册和回归，以清理债务为界，而不是无限期等待。根目录收割后，在前領導人 PID 的查找成功使用新进程证明了数字标识的再利用：POSIX 禁止 PID 再利用，而原进程组仍然存在。后端随后标记了原组安顿下来，从不信号替换标识。根目录退出是从子项——监视器更新的返回代码中观察到的，而不是等待管道 EOF，因为后代可能保留一个管道写入方。树空观测结果是绑定和可伪造的；代理进程传输仍然执行根目录收割。

## Windows 任务对象算法

H2b 使用标准库 `ctypes` 多于 Win32. 它创建了一个未命名的工作对象，设置 `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`，创建了明确的匿名标准流句柄，并以 `EXTENDED_STARTUPINFO_PRESENT`，`CREATE_UNICODE_ENVIRONMENT`，`PROC_THREAD_ATTRIBUTE_JOB_LIST` 和 `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 引用 `CreateProcessW`。因此，工作成员关系和继承允许列表在初级线程运行之前存在。

创建成功后，父进程立即关闭所有子进程侧的管道句柄和线程句柄。任何中间步骤失败，均须关闭属性列表、管道、进程与线程句柄以及 Job Object。已成功附着的子进程由关闭时终止机制回收。阻塞式 Win32 管道和等待调用经由面向执行器的有界传输层运行。清理进程时先禁止新的 I/O，请求取消同步流操作，并请求终止 Job。必须保留已发布的 Job 句柄，直到 ActiveProcesses 查询确认 Job 内已无进程。关闭最后一个 Job 句柄不能替代这项检查。随后在固定时限内等待流操作和进程等待操作结束。管道或进程句柄只有在相应的操作结算后才能关闭；一个未解决的句柄仍为后期重试所有，并报告为清理失败。只有在树空证明和每个保留 `CloseHandle` 成功后，才删除已公布的进程租约；宿主的关闭因此可以在关闭 Win32 执行器之前重试 a transition 失败。Kill-on-close 仍然是发布原生前期建造和附着回滚的故障保险，如果清理本身失败，其负责方会被单独保留。H2b 必须证明延迟取消，绑定收尾，可重试句柄闭合以及 Windows CI 上的并发创建子进程句柄隔离。

## H2c Harness 兼容性边界

H2c 位于 Harness 之下，并依赖公众 Hosting 工厂和契约的内向。它清楚地描绘了：

- `command` 到 `argv` 没有命令解析；
- 已经正常的绝对 `cwd` 不变；
- 完整的有效环境不变；
- stdin/stdout 改为管道，`stream_stderr` 改为 PIPE 改为 CAPTURE_TAIL；
- Hosting exit/tail/failure 值为现有的 Harness 形状；与
- `ProcessContainmentPlan` 到一个发出准备租约，它的清理保持了精确的一次。

适配器保留了 Current 容量，read/write/tail 限制类别，规划器异常标识，近亲能力，取消以及可代表子集的职责归属时间。Hosting 有意将原始 OS 失败细节修改为稳定的 Harness `ProcessHostError` 类。H2c 为暗色：在对等为绿色之前，不从 `loushang.harness.workspace.process.ProcessHost` 中生产装配根开关，并审查一个单独的激活变更。

Current 管理的封装可执行文件路径搭载 H0 公共请求故意不能代表的 POSIX 描述符。H2c 必须要么将案件保留在 Current 负责方上，要么另行审查不透明准备能力；它绝不能从 argv 中推断 FD，使用 `close_fds=False`或导入 Hosting 私有模型。因此，H2c 补全是指代表公共契约的兼容暗适配器加上一个密封描述符的可执行文件失败时拒绝操作关卡，而不是默不作声的决定权丢失。

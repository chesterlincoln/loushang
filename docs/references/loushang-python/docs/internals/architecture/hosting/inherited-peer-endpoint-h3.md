# H3 · 继承的对端通信端点

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/inherited-peer-endpoint-h3.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/inherited-peer-endpoint-h3.md)（机器辅助翻译）

## 用途和边界

H3 将 `HOST-CMP-ENDPOINT` 实现为私有资源管理组件，创建一对无名的宿主端和子进程端字节通道。它只公开有资源上限的宿主端点，并向进程平台适配器移交一次性继承能力。该能力绑定到具体后端。H3 还在两种进程后端中实现 H2 的私有移交接口。

H3 不公开端点工厂，不发布由进程和端点组成的会话，不选择协议或执行握手，不监听后续客户端，不向 argv 或环境变量添加地址，也不激活 Harness Worker 路由。原子装配与公共 `ChildSessionHostingPort` 留给 H4 实现。

## 职责模型

双对完全有两个职责归属分支：

| 资源 | 创建子进程前的负责方键 | 成功转让 | 失败或关闭 |
| --- | --- | --- | --- |
| 宿主读取/写入侧 | Endpoint 宿主租约 | 保留在租约中 | 租约关闭 |
| 子项 stdin/stdout 侧 | 单用途继承能力 | 匹配进程后端在原子创建子进程之后关闭父级的副本 | 能力关闭每份未转发的副本 |
| 屏蔽 I/O 操作键 | 端点传输 | 在调用方取消之后跟踪 | 传输关闭屏蔽并加入其中 |
| 端点容量 | 待保留或已公布的租约 | 租约正在运行时继续充电 | 仅在对清理和解后发布 |

旧版能力有4个私有状态：

```text
owned --matching claim--> claimed --spawn success + parent close--> transferred
  |                          |
  +-------- close ----------+-------------------------------> closed
```

后端不匹配不会消耗能力。秒声明，没有声明的传输或原生的数值格式错误失败为 `endpoint_transfer_failed`。如果关闭父级的子项侧复制失败，状态仍为重试可关闭；它从未被错误标记转移。

## 传输与进程流边界

继承的端点号占据子项标准输入和标准输出。这是机制映射，不是语义 stdout 发现：子项在其常规的 stdio 句柄中接收到双倍字节通道，Hosting 解释其字节无一字节。因此，用于继承的进程请求必须宣布 `stdin=CLOSED` 和 `stdout=DISCARD`；会话通过 `HostByteEndpoint` 拥有这两个方向，`ProcessLease` 不能暴露重复流负责方。子项 stderr 仍由进程请求独立管理。

没有描述符，句柄，地址，令牌或端点名称进入 argv 或完全有效的环境。这保留了 H0 实现的请求边界，并阻止初始化变量成为环境决定权。

## POSIX 机制

POSIX 端点后端使用一个未命名的 `AF_UNIX` `SOCK_STREAM` `socket.socketpair`。宿主套接字是非阻塞和不可继承的。子项套接字在父级中是不可继承的，并明确作为 `stdin` 和 `stdout` 到 `asyncio.create_subprocess_exec` 同时与 `close_fds=True` 和 `start_new_session=True` 同时提供。

创建进程时，在执行 exec 前将指定的子端套接字复制到文件描述符 0 和 1，然后关闭源描述符。整个过程不使用 `pass_fds`、监听器、文件系统会合、TCP 回退或隐式文件描述符继承。创建成功后，由负责移交的组件关闭父进程持有的子端套接字副本。必须证明子进程中不存在宿主端套接字。

## Windows 机制

Windows 端点后端创建了两个无名匿名管道：宿主写到子项 stdin，子项 stdout 到宿主读。只有子项 read/write 句柄仍然可以继承。它们在准确的 `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 中替换进程后端的普通 stdin/stdout 句柄；任务对象保留在 `PROC_THREAD_ATTRIBUTE_JOB_LIST` 中。因此，`CreateProcessW` 在初级线程运行前同时附加了树职责归属和树端点允许列表。

原始派生器将供应的端点句柄视为在整个获取过程中拥有的调用方。它既不在失败上关闭它们，也不返回父进程流句柄。在进程成功创建后，进程后端标记转录并关闭父级的子项句柄拷贝。子项 stderr 仍由进程传输单独创建并拥有。

同步管道 I/O 在专用执行器上运行，执行器的规模根据容量确定。调用方取消请求不会取消由宿主管理的原生操作。关闭端点时，先用每个执行器线程的标识调用 `CancelSynchronousIo`，等待所有跟踪中的操作结束，再关闭宿主侧的两个句柄。只有完成这些步骤后，宿主才能在关闭时停止执行器。通过固定的收尾时限控制内核异常的影响。H2 的原子 Job Object 路径已要求 Windows 10 或更高版本。缺少必要的 Win32 API 时必须拒绝操作，不能切换传输方式。

## 生命周期、限制与失败语义

`_InheritedEndpointHost` 在后端创建前的预留能力，与实时租约一起计算待定的预留。宿主修正每个读数的最大实时的端点字节以及每个写数的字节。原生内核缓冲区提供背压；Hosting 没有添加无约束应用程序队列。

关闭为幂等的和取消屏蔽。宿主关闭隔离标记新创作，取消待定的创作者，等待他们的回滚，关闭每一个发布的租约，然后关闭后端。在原生附着项在对子双方恢复之前，一个调用方不能恢复控制而取消。清理失败是聚合的，不跳过后面的清理。失败的对子关闭是可重试的，可以保留其容量债务，并且使宿主对新创建有过失；失败的对子闭合是可重试的；它从未被算作成功释放。

职责归属在一对象可以返回之前也存活了失败。Windows 后端记录任何在部分管道获取过程中未能关闭的原始句柄以及重试从后端关闭。一个提供商附着一对，然后在 Endpoint 宿主保留区上未将该对留下，直到一个关闭的重试解析为止。这些债务使用带类型的私有 `cleanup_failed` 原因，使 Session 宿主总额即使没有收到端点租约，但仍能保留自己的保留。

Endpoint 宿主发出的 `HOST-CMP-ENDPOINT` 生命周期观测结果带有不透明端点负责方，可选的集合会话关联，并精确后端标识。观测结果回调是不持有所有权的，不能否决或延迟资源状态转换。

per 闭合在写入时以读作 EOF 或 `peer_closed` 表示。后端创建失败映射到 `endpoint_unavailable`；目标不匹配，无效的流地形，再利用或父级复制将失败映射传输到 `endpoint_transfer_failed`。两者均不主张 Worker 健康或协议意义。

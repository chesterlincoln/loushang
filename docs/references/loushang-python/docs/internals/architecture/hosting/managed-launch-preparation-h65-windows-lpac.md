# H6.5 · Windows LPAC 受管进程的启动准备

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/managed-launch-preparation-h65-windows-lpac.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/managed-launch-preparation-h65-windows-lpac.md)（机器辅助翻译）

## 设计目的

H6.5 定义了 PLC9C5 C5.5 要求的与 Product 无关原生机制。它拥有 Windows profile/SID/DACL 操作，LPAC 进程属性，精确的句柄和 Job 装配，原生令牌验证以及可逆的原生清理。它不知道 Product，Plugin，Worker，Sandbox 策略，准入的要求性，Session 路由，恢复预算或语义发布。

现存的 H6.3 `windows-restricted-direct-import-pe-v1` 配置仍然是可信任的载荷机制配置。H6.5 增加了一个不同的 `windows-lpac-contained-pe-v1` 配置；它不会削弱或重命名 H6.3。

## 契约边界

信任的装配通过现有的 H6 预留范围捕捉模型提供了两个私有的有类型的规格：

1. 含有不透明 receipt/attempt 键、精确锁定的运行时闭合标识、预期 profile/SID 指纹的固定授权项意向和调用方 -- -- 拥有的持久化生命周期证人的尝试 provision/verify/cleanup 规格；与
2. 一个尝试捕获规格，包含提供配置指纹，精确进程启动请求，executable/cwd/content 标识，抓收尾代次，平台标识和尝试令牌。

Hosting 只返回绑定的不透明凭证和 H6 原生材料。它从不返回一个路径，配置摩尼克尔，SID，ACL，令牌，描述符，句柄，Job 或后端实例。未来的实现对 `loushang.hosting` 来说仍然是私有的；未添加公共作者 SDK 或顶级 Hosting 导出。配置的创建和 DACL 的变更仅在调用方持久地将准确的尝试注册为有效后才发生；一个准入探测器没有原生变更。

## 精确 Runtime 闭合

授权项目标是专用不可变 Worker 运行时闭合，而不是 Plugin 包根目录。软件包负责方必须单独公布一个根目录，只包含该 Worker 要求的被获准的可执行文件和不可变文件的准确性。可执行文件和 cwd 是该根目录的后代。没有清单，凭据，其他贡献，用户文件，可变缓存，symlink/reparse 点，外部硬链接，设备路径，UNC 路径或备用数据流被接受。

H6.5 供给者：

- 打开运行时根目录，可执行文件，cwd，及其完整的本地容量祖先链，不跟随复刻点；
- 验证文件类型，volume/file 标识，链接计数，绑定的树形，内容摘要以及专用根目录内部的封装；
- 仅给予确切的软件包 SID 读取、执行和转录的权利；
- 拒绝写入、删除、职责归属、DACL 变更、超出确切闭合的递归性继承或任何先前存在的更广泛的授权项；与
- 重新检查授权项，并在每创建子进程之前锁定标识。

尝试特定的 AppContainer 配置文件系统是唯一可写决定权的。0-能力 LPAC 没有获得注册表决定权；特别是，它没有被授予 `registryRead` 能力。Hosting 为每个尝试创建一个新鲜的配置，并且从不重复前身的私有文件或 OS-owned 配置状态。Windows 仍然是配置根目录和 `Temp` 上的软件包 SID ACL 的负责方；Hosting 记录在状态的私有证人中都是目录标识，并且从未重写这些平台的拥有 ACLs。工作树落定后，Hosting 执行定界的，不跟随校验并移除确切的 `Temp` 抓取子树，拒绝 reparse points，外国硬链接，流，设备，深度，条目计数以及字节数的溢出。并发敌对的同用户进程在声明的威胁模型之外。Hosting 不重复重释或删除由平台负责的配置布局。由于所有原生句柄关闭，`DeleteAppContainerProfile` 是唯一一个删除完整的 OS 配置，剩余文件系统存储和私有注册表状态的负责方。清理模糊性或残留性会阻断一个后继器。

## 资源准备状态机

调用方仍为持久化事务负责方；Hosting 是原生副作用的参与者。调用方在要求下一个副作用前，必须坚持每状态转换到 CAS：

```text
ABSENT
  -> RESERVED
  -> PROFILE_CREATED
  -> GRANTS_APPLIED
  -> VERIFIED
  -> ACTIVE
  -> CLEANING
  -> GRANTS_REVOKED
  -> PROFILE_DELETED
  -> SETTLED

any uncertain native effect -> DEBT
```

每个 Hosting 结果绑定操作非 ce，前状态指纹，receipt/attempt 键，原生 profile/SID 指纹，runtime/profile 标识指纹，Grant 摘要和平台标识。原生调用开始后的异常被视为可能有效。调用方记录 `DEBT`；它不创建、批准、撤销或删除重试，仿佛没有副作用。

Windows 曝光确定性软件包 SID 衍生，但没有公开的只读 API 可以证明任意的配置 moniker 是否注册。恢复因此从未编造过这样的查询。`RESERVED`，`PROFILE_CREATED`，`GRANTS_APPLIED`，`CLEANING`或 `DEBT` 记录可以重建一个没有路径的清理——只能从其持久化尝试 id，高通操作非 ce，生命周期指纹，确定性 moniker 以及衍生出来的 SID 中重建一个凭证。该证人不能授权发出或批准创作。它只允许精确的软件包 SID DACL 撤销和限定的 profile/private 状态删除；缺额授权项和缺额配置是成功的清理回放。普通创作时观察到的已经存在的配置，意外的 SID，拓宽或部分 DACL，改变的闭合标识或未知的私有状态是 foreign/ambiguous，不能采用来进行发出。决定性的 `ERROR_ALREADY_EXISTS` 生成碰撞产生无尝试负责的原生副作用，并且决不能签发清理凭证或删除该外国配置。清理只允许通过精确的清理尝试记录，并且只有在调用方证明没有被接纳的尝试仍然可以运行之后才能允许。重复的清理精确是幂等的；与配置无关的授权项从未触及过。

此由调用方负责的日志防止在 `CreateAppContainerProfile` 和回执发布之间发生崩溃，无法静默地将未知的配置转换成决定权。它还防止两个 Product 或宿主进程同时提供或清洗相同的尝试。

进程树收尾和封装收尾是独特的结果。关闭最后一个任务句柄可能证明树不存在，但不能证明 DACL 授权项配置文件系统或私有注册表状态被移除。Hosting 为这些边缘发出单独的不透明观测结果；只有调用方可以加入到其版本的持久化清理收尾中。

## LPAC 进程构建

尝试捕获负责方遵循了现有的 H6 附加前取消和单用途状态机。其最终的同步副作用组成了一个 `STARTUPINFOEX` 属性列表，精确包含：

- `PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES`，与预期的软件包 SID 和0能力 SIDs；
- 带有 `PROCESS_CREATION_ALL_APPLICATION_PACKAGES_OPT_OUT` 的 `PROC_THREAD_ATTRIBUTE_ALL_APPLICATION_PACKAGES_POLICY`；
- `PROC_THREAD_ATTRIBUTE_JOB_LIST` 必须指定启用关闭时终止机制的确切 Job；与
- `PROC_THREAD_ATTRIBUTE_HANDLE_LIST` 只有 Worker 端点 stdin/stdout，而由 Hosting 负责的已丢弃的 stderr 句柄。

进程被创建为暂停。Hosting 附进程负责方，验证子项令牌为 LPAC 令牌，准确为软件包 SID 和0能力，并在恢复唯一初始线程之前验证 Job 成员关系。父级侧精确属性清单是继承决定权；子项自报从不生产授权证据。验证失败在线程执行前终止并排出任务。OS 创建前的失败收到 H6 前的副作用回执；确定性的假进程创建结果接收未结算的进程回执；每个模糊的后副作用结果被围起来。

不允许使用继承的环境。Hosting 验证 OS-returned `<LocalAppData>\Packages\<profile>\AC` 布局，生成宿主 `LocalAppData`，种子 `LOCALAPPDATA`，`TEMP`和以下的 `TMP`，宿主根目录因此 `CreateProcessW` 完全执行一个 AppContainer 重定向到选定的配置。`SystemRoot` 来自一个明确的 OS API。每个键和值由执行闭合指纹覆盖；`PATH`，代理变量，凭据，用户 Shell 配置，Python 变量，加载器控件和调用方提供值缺失。原生子项甲骨文只报告 boolean/categorical 结果，并限定指纹。

LPAC 环境包含没有注册表能力。通过 `GetAppContainerRegistryLocation(KEY_READ)`，no-CRT oracle 证明当前配置的注册表根目录甚至无法打开读取。它不会触碰环境 `HKEY_CURRENT_USER` 预定义的句柄，它不是一个有效的 LPAC 探测器。这种否认是0 -能力配置的蓄意后果，而不是刮伤存储失败。一个需要 `registryRead` 的未来 Product 运行时是不同的，严格来说是宽的配置，必须获得单独审查的策略 id，闭合，原生甲骨文和激活决策。

## 原生安全性判定依据

强制 Windows AMD64 甲骨文发出一个目的建造的无-CRT 子项，并从内部证明子项：

- LPAC 令牌，精确的软件包 SID，0能力计数，所有应用程序软件包选择退出有效；
- 确切的运行时闭合是 readable/executable，但不可写入或删除；
- 配置私有文件系统抓痕可写，无法通过 reparse，链接，流或路径 traversal 逃脱，而注册表访问被拒绝；
- 无法打开不相关的同用户文件，也不能打开带有变更、VM 或句柄复制权限的同用户进程；
- 由父级创建的回路监听器通过不受限制的控制进程可以到达，但无法通过单独的0-能力 LPAC 探测器到达；探测器在 WinSock 初始化、套接字创建和连接之前发出一个受限的会话记录阶段，任何成功的连接都会使报告失效；
- 只有端点和 stderr 句柄的准确数字是继承的；与
- 拒绝后代的创造或如果平台允许，则其后代仍留在原子分配的工作之中；无论是哪种方式，完整的树消失在收尾之前。

主，网络和后代探测器各自拥有一个新鲜的尝试特有配置以及精确的一个根进程。每个探测器在下一个配置创建之前就解决其任务、授权项、刮伤和配置；证据专用进程分离从不削弱一个 - profile/one attempt/one 根目录规则。

网络探测器在精确的尝试阶段只接受 `WSAEACCES`，在 `WSAStartup` 阶段只接受 `WSASYSCALLFAILURE`；后者是 WinSock 在底层提供商或目录系统调用无法完成时返回的通用结果，仍可证明零能力子进程没有获得可用的网络栈。负句柄和平台探测器也可以接受精确的 `STATUS_INVALID_HANDLE` 故障快速终止，当定界绝对会话记录证明目的制造的探测器已经到达唯一未完成的操作时。早先的、不同的或模棱两可的终止报告未能提交。

该报告还注入了 profile/SID/DACL/runtime/private state/platform/handle 替代，取消在每次获得和进程副作用，早期退出的两侧，令牌验证失败，恢复封存清理断层，并发 provisioning/cleanup，同步不测，path/secret/handle 哨点校正。缺少 LPAC，选择退出，任务列表，令牌检查，DACL 或原生编译器支持失败了所需的 CI 任务而不是跳过它。

## 来源放置和依赖规则

实现只可延长：

- `src/loushang/hosting/_windows_launch_preparation.py` 用于私有 provision/capture 规格和原生负责方状态；
- 生 Win32 绑定和准确 attribute/token/DACL 操作的 `src/loushang/hosting/_win32_process.py`；与
- 对应的进程后端双分发的 `src/loushang/hosting/_windows_process.py`。

只有在 H6.5 实现评审显示供给和尝试职责归属不能在当前的模块中保持凝聚力的情况下，才可引入单独的文件；肯定还是 Hosting 私有的。Hosting 导入无 Harness 模块。H6.5b 本身添加了无 Harness 使用方。C5.5c 状态转换只允许现有的 `src/loushang/harness/worker/_native_profile_bridge.py` 懒散导入，精确的被审查的私有 H6.5 符号。

现有的 PLC9B AppContainer 适配器仍然为软件包所有。以后可能会重新用电路来消耗一个公认的与 Product 无关注入的 Hosting 能力，但 H6.5 不导入它，复制它的软件包协调器，变更它的行为或者使用它的报告作为 H6.5 证据。

## 范围之外

- 任意 Windows 可执行文件，Python 运行时，动态 Plugin 加载或普通 AppContainer SDK；
- 网络能力，COM/registry/device 能力，UI，剪贴板或交互式桌面访问；
- 远程服务，幸存的进程采用或交叉 user/service 配置；
- Product 选择，required/optional 解释，Session 发现，Worker 协议，就绪状态，回退或领域发布；与
- Current 负责方删除或默认激活。

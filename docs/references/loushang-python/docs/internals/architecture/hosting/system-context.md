# Hosting 系统环境

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/system-context.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/system-context.md)（机器辅助翻译）

## 逻辑环境

```mermaid
flowchart LR
    HARNESS["Harness authority and domain owners"]
    PREP["Harness preparation / Sandbox adapter"]
    WORKER["Harness Worker protocol and supervisor"]
    APPHOST["controller-process AppHost launcher"]
    HOSTING[["Hosting"]]
    OS[("Local operating system")]

    HARNESS -->|admitted exact launch| HOSTING
    PREP -->|preparation lease and final validation| HOSTING
    HOSTING -->|process + endpoint operations| OS
    HOSTING -->|process lease + host byte endpoint| WORKER
    APPHOST -->|complete foreground AppHost executable| HOSTING
```

此图中的所有边缘都被接受 Target 关系；H0. 中没有一个是 Current 使用方边 Hosting 看到一个准确的请求和一个准备租约。它没有看到用户意图，Plugin 选择，策略规则，审批 UI，Worker 帧或领域发布。

## 逻辑参与方与变化来源

| 执行主体或变更 | 边界影响 |
| --- | --- |
| 值得信赖的使用方 | 需要职责单一的端口；不使 Hosting 成为准入负责方 |
| 外部准备负责方 | 需要一发 preparation/validation/cleanup 端口而不导入负责方 |
| 本地 OS | 创建子进程，句柄传输、等待和进程 -tree 清理需要平台适配器 |
| 进程退出与调用方取消 | 需要趋同的生命周期语义而非 Product 回调 |
| 继承的对等点端点类型 | 需要 Worker/RPC 分帧或 AppServer 监听器语义的字节导向行为独立 |
| 诊断信息使用方 | 需要编辑观测结果槽，而不是日志子系统依赖 |
| 跨产品 AppHost | 可能请求精确 foreground/daemon 进程机制不转让 Product 路由或 AppServer 决定权 |

Plugin，Worker 协议，LSP 协议和能力图不是内部 Hosting 元件变更的来源。它们在黑匣子边界上方仍然具有意义。

## 物理环境

### 当前观测到的模块位置

```text
loushang.harness.workspace.process     process records, local spawn, Host
loushang.harness.tools                 Policy/Approval-bound launcher
loushang.harness.sandbox               containment preparation and cleanup
loushang.harness.worker                Worker launch identity/protocol/supervisor
```

没有原生 Worker 端点绑定或真实的平台 Hosting 负责方。H0 增加了 `loushang.hosting` 契约模型软件包；H1 只添加了私有的，假背负的进程生命周期宿主核心。Current Harness 使用方仍保留在现有的负责方上。

### 接受目标位置

```text
same installed loushang distribution
  loushang.hosting
    contract model
    process lifetime host
    inherited peer endpoint host
    child session host
    POSIX / Windows platform adapters

  loushang.harness
    authority + Sandbox preparation adapter
    Worker protocol / supervisor / journal / domain adapter
    compatibility facades during migration
```

分离的分发包装，一个辅助函数守护进程，远程 RPC 以及持续重排元数据，都在目标之外。

与嵌入式，前台，附属文件和守护进程应用程序配置的关系由 [托管应用支持边界](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/key-designs/hosted-application-support-boundary.md) 定义。

## 提供的接口

### 进程 Hosting 端口

接受精确的已实现的本地进程请求加上负责方供给的准备租约并返回进程租约。租约拥有绑定的流访问，等待，终止，关闭，退出观测结果，并编辑了诊断信息。

此端口适合当前 LSP 托管等信任的使用方。它不是直接给予 Plugin 或 Worker 子项的。

### 子 Session 托管端口

接受精确的子项会话请求加上由负责方提供的准备租约和原子返回：

- 进程租约；
- 继承的对等位字节端点的宿主侧；
- 中性 creation/transfer 观测结果键。

端口不返回子项端点，生 descriptor/handle 工厂，产物，平台后端或重联的监听器。

## 依赖的接口

### 启动准备端口

使用方提供了狭义的适配器，实现了任何由调用方负责的 wrapper/containment 设置，为最后一个安全前创建子进程点提供最终 `verify_current` 操作，并拥有幂等的清理。

Hosting 保证，当这个端口被调用和清洗。Hosting 没有声明，返回的准备是授权，批准或包含。Harness 只能用它自己的 Policy/Approval/Sandbox 证据和装配关卡制造这些声明。

### 生命周期观测结果接收端

一个可选的使用方负责的汇接受受限的 Hosting 观测结果记录。接收端不能影响发出或清理。失败到记录观测结果不会将资源职责归属或轮次日志传输到生命周期真理中。

### 平台后端端口

进程和端点组件需要内部平台端口才能准确 OS 操作。只有 Hosting 装配根选择它们。他们不是公开的 extension/plugin 契约。

## 权限与信任边界

| Fact 或决策 | 单曲负责方 |
| --- | --- |
| Product/Plugin 选中并信任 | Product 与 Harness Plugin 负责方 |
| 动作 allowed/approved/authorized | Harness 策略、审批、授权 |
| 需要装设并正在使用 | Harness Sandbox 负责方 |
| 准确的 OS 进程 created/exited/reclaimed | Hosting 进程生命周期宿主 |
| 准确的继承的端点对 created/transferred/closed | Hosting 继承的对端端点宿主 |
| AppServer 监听器已绑定/已接受/已关闭 | AppServer 传输负责方 |
| 进程 + 端点原子发布 | Hosting 子项 Session 宿主 |
| Worker 已握手、健康或已隔离 | Harness Worker 协议与监督器 |
| restart/adoption 允许 | Product/Harness Worker 生命周期负责方 |
| 能力代次 published/retired | 精确 Harness/领域代次负责方 |

Hosting 观测结果可能是对更高层次的证据记录的投入。他们从来不是其他排的替代品。

## 状态、临时文件、日志与句柄

- Live Hosting 状态是内存中和租约负责。V1 没有写持久化进程注册表或采用日志。
- 原生 IPC 应基于 anonymous/handle。没有文件系统的会合点或者 stdout 报告的地址是正常的路径。
- AppServer 监听器是一种不同的地形学。他们被接纳的路径，私有目录，认证接受循环，连接生命周期仍然与 AppServer 传输负责方保持联系。
- 如果平台实现证明是不可避免的临时交付物，则调用方提供已经接收的运行时根目录；Hosting 创建了负责方私密，不可理解，租约绑定的子项，并在每近路径上将其移除。Hosting 从不选择 cwd，用户家或工作区作为回退。
- stderr 尾巴和生命周期观测结果被定界。Hosting 不选择日志目录或保留策略。
- 环境值，继承的句柄值和临时路径不是普通状态或审计字段。
- 剪贴板和图像载荷与 Hosting 没有关系，并与其现有的负责方保持关系。

## 禁止跨越的边界

- `loushang.hosting` 导入任何 Harness 或 Product 模块；
- Hosting 接受 Plugin 声明，工具请求，能力 IDs 或 Worker 协议消息；
- Harness 将 Hosting 观测结果显示为封装物或发布证明；
- Plugin/Worker 代码接收一个原始派生器，进程宿主，端点工厂，准备负责方或继承的环境凭据；
- 使用 PID，一个端点地址，stdout 文本或握手作为持久化负责方标识；
- 引入一个传输回退，其安全性和清理属性没有通过相同的平台契约。

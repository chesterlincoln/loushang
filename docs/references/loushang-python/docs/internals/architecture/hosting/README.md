# Hosting 进程托管架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/README.md)（机器辅助翻译）

## 适用范围

Hosting 是管理本地子进程执行的通用基础层，不依赖具体 Product。它负责创建和管理本地进程及通过继承获得的对端字节通道，并将二者作为一个子会话统一管理，保证生命周期操作的原子性和资源使用上限。

Hosting 的范围按职责界定。它负责与操作系统交互时的生命周期、标识、资源、可移植性、取消和失败语义，因此不能仅按软件包目录来划分。其架构位置已由 [ARD-002：Hosting 顶级位置](../decisions/ARD-002-hosting-top-level-placement.md) 确认。

## 负责的事项

- 不通过 Shell 创建本地进程，并确保每个进程的生命周期只有一个负责方。
- 限制进程容量，管理标准流、退出收尾、终止请求、强制终止回退及进程树回收。
- 创建可继承的原生对端端点，明确父子进程各自持有哪些句柄。
- 将进程和端点作为一个子会话原子地创建，失败时回滚。
- 选择平台后端，遇到不受支持的平台时明确返回失败。
- 中性观测结果大约资源 Hosting 实际创建和关闭。

## 不负责的事项

- Product 或 Plugin 选择、信任、准入、安装或激活；
- 策略、审批、授权、凭据、Sandbox 策略或声明认为发出安全；
- Worker 分帧，握手，心跳，请求关联，重新启动，持久化尝试日志或领域代次发布；
- 工具语义，LSP 语义，能力关系图，注册表或管理改为模型；
- 远程执行，调度，守护进程发现，实时的进程采用或幸存的进程重排；
- AppServer 监听器选择，接受循环，传输认证，连接路由或慢客户端策略；
- 持久化 Session 状态，日志保留，追踪存储，剪贴板，图像或 Product 交付物意义。

## 直接参与方与相邻模块

| 执行主体或范围 | 与 Hosting 的关系 |
| --- | --- |
| Harness 装配根目录 | 初始信任的使用方；提供已获准的请求，并负责解释安全与领域语义 |
| Harness Sandbox 适配器 | 执行所需的 preparation/cleanup 端口；Hosting 把它当作机制，而不是安全性的证明 |
| Harness Worker 主管 | 接收子项会话租约和字节传输；保留协议并重新启动职责归属 |
| 跨产品 AppHost | 其控制器侧启动器可精确请求完整的前缘 AppHost 可执行文件的托管；目标进程装配和应用程序含义仍然在 Hosting 之外 |
| 本地操作系统 | 创建进程，descriptors/handles，端点对，退出状态和终止效果 |
| 未来信任的宿主作用域 | 只有在实际使用大小写和父级级依赖评审后，才会消耗相同的端口 |
| Plugin 作者 SDK / Worker 子项数据 | 从未收到 Hosting 负责方，生进程宿主或端点工厂 |

## 直接子项组件

| ID | 组件 | 负责的事项 |
| --- | --- | --- |
| `HOST-CMP-CONTRACT` | Hosting 契约 Model | 不可变请求，租约，观测结果，稳定的失败类别以及需要的端口形状 |
| `HOST-CMP-PROCESS` | 进程生命周期宿主 | 进程容量，创建子进程附着，stdio，退出汇合，终止以及直接利用 |
| `HOST-CMP-ENDPOINT` | 继承的对端端点宿主 | parent/child 端点对，句柄 allowlisting/transfer，字节传输和端点清理 |
| `HOST-CMP-SESSION` | 子会话宿主 | 将进程和端点作为同一个原子事务处理，并统一管理两者的生命周期 |
| `HOST-CMP-PLATFORM` | 平台适配器套装 | 精确的 POSIX 和 Windows 机制和失败时拒绝操作平台选择数据 |

详细的职责和允许的边缘在 [组件模型](component-model.md) 中。候选项发现和精细化分别作为校验证据保留，而不是作为最后的模型处理。

## 核心不变量

1. 进程，PID，描述符，地址，握手或 log 行从未变成策略，审批，Sandbox，Plugin 或领域决定权。
2. 每个 OS 资源都有精确的一个活负责方和一个幂等的接近路径。
3. 子项会话发布内容是原子式的：调用方既接收运行过程租约，又接收主机端点或接收结果均不。
4. 只有子项端点才能继承，只能继承预定的创建子进程；父级端点和环境句柄不是继承的。
5. 取消从不放弃进行中的创建子进程，端点，进程树或外部准备清理。
6. 单是 PID 就永远不是持久化标识；v1 不会重新附着到幸存的进程上。
7. 原生字节传输只携带字节。分帧和领域的含义仍然在 Hosting 上方。
8. 平台行为不受支持或尚未验证时，一律拒绝。不得静默回退到 TCP、标准输入输出、通过文件系统会合或无隔离的运行方式。
9. Hosting 不选择用户家，工作区，日志或持久化状态根目录。任何不可避免的临时交付物是调用方根基，负责方私有，租约绑定，并在清理期间被移除。
10. Hosting 观测结果只报告 Hosting 事实，从未合成调用方拥有的安全或业务证据。

## 词汇和继承的原则

- 继承 [Loushang 架构原则](../loushang-architecture-principles.md)，特别是稳定的基础层，结构安全，显式决定权和 verification/traceability。
- **进程租约**：对 Hosting 管理的一个子进程享有排他性的生命周期管理能力。租约既不是持久身份标识，也不代表授予权限。
- **继承的对端端点**：一个 host/child 本地字节通道只转让给预期的子项，而不需服务发现或 stdout 地址谈判。这不是一个 AppServer 监听器。
- **子会话**由 Hosting 统一管理，包含一个进程租约和一个通过继承建立的宿主侧对端端点。两者作为不可分割的整体处理。它与 Harness Session 及 Worker 协议会话是不同的概念。
- **准备租约**：调用方提供准确的创建子进程材料，最终校验和清理。Hosting 不重新将其解释为授权或封装证明。

## 装配、交互与依赖

- [系统环境](system-context.md) 定义了逻辑和物理的边界，信任流量，提供了端口，并且需要端口。
- [组件模型](component-model.md) 定义了最终组件，装配，主要相互作用以及 intended/forbidden 依赖。
- [托管应用支持边界](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/key-designs/hosted-application-support-boundary.md) 定义了嵌入式，前台，附属文件和守护进程配置如何与 Hosting 相关而不将 AppService 移动到这个作用域。

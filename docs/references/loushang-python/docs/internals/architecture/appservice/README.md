# AppService 应用服务架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appservice/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appservice/README.md)（机器辅助翻译）

## 会话恢复契约

AppService 继续负责附着、控制器和执行管理，通过职责单一的 Product 端口查询就绪状态和已持久化的输入。它不另设准备队列。

相关恢复契约 [ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md)，[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md)和 [ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)。该设计获接受并不意味着可写版本已具备发布条件或性能已达标。

原范围客户端可以与 `resume_subject_digest` 一起观测到一个恢复主题，并与 `require_current_resume_subject` 同步重新验证。这些条目检查拥有的客户端作用域，实时 attachment/controller 代次，规范成员和 Session，原 Session 接受状态。定界指纹包括原生执行应用程序的服务实例和精确的目标作用域。无法提供缺席的执行实例。观测结果不选择一个执行端口，绑定一个执行，引用 Product 代码或保留被接受的工作。

此依赖观测结果不是一个 Product 权限，审批事实或副作用收尾回执。Product 借用人必须提供准确的目标 Session，并在变更边界时重新检查相同的原生负责方。Coding 可以将这个负责方选择装入它的原确切审批请求；控制器接收或丢弃选中的负责方无法重用事实。默认托管恢复激活和其余的 admission/effect 生产方在 ARD-006 下仍然需要集成。

选定的作用域执行提交路径与基于注册表的旧版轮次路径，都会将原始作用域、控制请求和观测到的指纹传入现有执行注册表创建的任务。稳定提交还会传入原始提交 ID，旧版 Ack 没有稳定 ID。调用方在准入或收尾后重置任务局部的借用。Product 访问时重新检查最初持有控制权的对象是否仍然有效。因此，控制权接管会使恢复操作的借用失效，注册表仍负责之前已受理的普通任务及其收尾。可选函数绑定到同一个作用域实例，不另设控制器表、执行台账或权限状态。Coding 在现有的可选托管执行桥接处使用该借用。

`SessionSnapshotV1.submission_mode` 为该精确的绑定选择客户端交付契约。普通的会话默认到 `legacy`，并与原快照字段进行序列化。在明确执行配置下恢复绑定序列化可选 `submissionMode: execution` 字段，允许重新附图客户端使用稳定的提交台账而不测试等待直到完成的遗留操作。

## 设计目的

AppService 是与传输无关托管应用边界在注入 Product Session 端口。它拥有命名为 MuxSpace 成员关系，每集修订版本协调，托管会话职责归属，附加初始化，并定界逻辑交付。它不拥有 AppServer 监听器，byte/frame 缓冲区，认证，AppHost 装配，Hosting 进程机制，Product 策略或 UI 状态。

[已执行 G16 配置](../appserver/detachable-local-workspace-g16.md) 增加了一个可选的语义客户端作用域：每客户端控制器决定权，应用程序拥有的被获准的执行和控制损失交互收尾。`client_scope.ScopedAppServiceV1` 在一服务上明确安装了这个策略，并创建了绑定的 `ScopedAppServicePortV1` 能力。其私有操作负责方保留了与交付取消无关的已获准工作；其私有交互策略否认了控制丢失的问题。AppHost 的可选本地部署现在将其公开准备的作用域工厂装入本地传输。在异步 stop 收尾之前，一个同步作用域隔离标记停止了新的客户端动作，而本身并不取消被接受的工作。默认外观接口没有边缘；普通 G11/G14 行为不变。单独安装的 Coding `loushang-mux` 命令明确将这个策略与真 Product 会话组成；它不在此添加传输或 Product 依赖。应用程序必须在曝光客户端或启动执行之前安装，并且决不能将未扫描的客户端遗留项暴露给相同的未信任的同行。

公共 API 保留 `AppClientScopeV1` 作为与 `ScopedAppServicePortV1` 相同的具体类型；声明级和运行时级名称仍然是兼容性的旧版。`AppServicePortV1` 是这个外观接口提供的单独共享的协议，而不是第二个负责方或范围协议的变体。该应用程序独立于传输创建；认证留在选定的连接边缘上。现有的应用程序 operation/interaction 负责方，作用域标识和 `open_client_scope()` 保持不变。参见 [规范/旧版名称表](../appserver/README.md#service-port-names-and-legacy-compatibility)。

当前的实现包含：

- `ports.py`：独立拥有的托管会话和解析器协议；
- `runtime.py`：MuxSpace，成员，Session 和附着生命周期；
- `client.py`：进程内调用方外观接口执行 AppServer 的与传输无关 `AppServicePortV1` 契约；
- `continuity.py` 提供 G13 的严格期望状态记录，以及租约和存储端口。
- `continuity_file.py`：准确的根目录私用原子 JSON 适配器，每个应用程序键有一个 OS-released 锁；
- `continuity_runtime.py` 负责已发布的恢复尝试，并保证 Session 和 MuxSpace 要么全部重建成功，要么均不生效。
- `__init__.py`：故意小公号外观接口。

单独的 [可选 Product 执行契约](execution-contract.md) 增加了调用标识，全调用收尾和复合快照校验。它的辅助函数和明确建造的真 Coding 适配器得到实施。[执行服务](execution-contract.md) 拥有实例本地提交台账，独立收尾，范围恢复以及可选版本的本地协议。

## 依赖与职责归属

```text
AppService -> AppServer protocol
Product outer adapter -> AppService ports + Product/Harness/AppHost public contracts
Harnesstui Hosted Profile -> AppServicePortV1 + AppServer protocol
apphost.application -> AppService
apphost.continuity -> apphost.application + AppService

AppService -/-> AppHost / Hosting / Harness / Product / Harnesstui / TUI
AppServer -/-> AppService / AppHost / Hosting / Harness / Product / UI
```

AppService 调用 Product 只通过 `HostedSessionResolverV1` 和它归还的拥有的 `HostedSessionPortV1`。服务外的 Product 回调运行和总锁。一个 Session 在 G11 中最多属于一个 MuxSpace，而每个 MuxSpace 则独立地将自己的成员关系序列化。确切的托管会话输入端口属于这里，因为它描述了 AppService 的语义要求。A0.4 的通用 `appserver.ports` 绑定仍为 AppHost 装配结构，不是运行时 Session API。

## 生命周期

在 Session 快照被俘之前保留一个附着。AppService 然后验证相同的成员关系修订版本，并严格在每快照游标之后激活交付。并发成员关系变更或游标间隙需要新的快照。每个附着都有一个无阻的逻辑邮箱；溢出物将附着隔离，仍允许明确分离。

分离不会关闭 MuxSpace 或 Session。移除成员与关闭 Session 仍使用独立标志。关闭 mux 时先停止准入，再结束附着，最后关闭其管理的 Session。服务关闭操作幂等，负责所有剩余 Session 的收尾，包括显式指定为暂不放置的 Session。

G12 不将生命周期决定权移动到 AppService。可选外置 `apphost.application` 负责方隔离标记并在 AppHost 前关闭此服务，而 AppService 继续只知道其注入的与 Product 无关解析器。

G13.1 - G13.2 执行公认的严格的 record/store，可选的持久化 AppService 变更和全或无的恢复。AppService 从未发现过路径或 acquires/releases 它的租约。已执行的可选 `apphost.continuity` 负责方持有租约至 G12 收尾；Product/Harness 仍为规范 Session 恢复的权威。

## 范围之外

Current G11--G13 没有连接，监听器，传输调度器，认证，IPC，WebSocket，守护进程，进程控制器或多客户端控制器接收。G13 只涵盖明确的持久化协调重建；默认嵌入式配置和安装的 Coding CLI/TUI/SDK 路由保持不变。

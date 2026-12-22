# AppServer 应用协议架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appserver/README.md)（机器辅助翻译）

## 首条消息的模型选择

受管连接通过只读操作 `workspace/models` 返回已有的 `sessionModels`。对于已注册的 Workspace，按其路径查询。对于新建的临时 Workspace，按全局配置查询。请求本身不具有 Mux 或 Session 控制权。AppService 将查询委托给 Coding，由 Coding 根据自身设置和目录解析模型。

GUI 将模型选择保存在未发送的草稿中。提交时，先绑定到已确认的 Session，通过现有的 Session 控制接口确认或应用模型选择，再提交草稿。

<a id="service-port-names-and-legacy-compatibility"></a>

## 服务端口名称与旧版兼容性

规范名称和兼容性化名

| 旧版公共类型 | 规范导入名称 | 类别 |
| --- | --- | --- |
| `AppClientV1` | `AppServicePortV1` | 共享 17 方法服务协议 |
| `SessionDiscoveryClientV1` | `SessionDiscoveryPortV1` | 可选发现协议 |
| `ExecutionClientV1` | `ExecutionPortV1` | 可选执行协议 |
| `ResumeInputLookupClientV1` | `ResumeInputLookupPortV1` | 可选恢复查找协议 |
| `ManagedMuxCreationClientV1` | `ManagedMuxCreationPortV1` | 可选创建协议 |
| `ManagedMuxCloseClientV1` | `ManagedMuxClosePortV1` | 可选 close/result - 读协议 |
| `appservice.client_scope.AppClientScopeV1` | `appservice.client_scope.ScopedAppServicePortV1` | 具体的应用程序创建决定权外观接口 |

每个规范名称都是对它现有的模块中原类型对象的指派。旧的导入，运行时名称，协议成员和精确模型的检查仍然兼容。共享的协议没有控制器或生命周期状态；的外观接口执行，同时保留原有的控制器成员关系和交付围栏。AppService 仍然拥有语义操作；AppServer 仍然拥有这些协议声明。没有作用域是拆分。

服务连接存储 `_service_port`；带类型的分发和前台装配命名他们的操作目标 `service_port`。公共 `client=` 参数，`.client` 获得器，能力获得器和 `open_client_scope()` 保留其拼音。真正的调用方外观和远程代理保存客户端名称。单独的 `AppServerProductPortsV1` 绑定不变。

这个交付改进了来源词汇，并服务路径可读性。Runtime 反射和现有的异常文本仍然可以显示遗留的客户端名称。它的变更没有方法形状，传输值，协议版本，默认路由，认证或接受工作生命周期。

## 可选 Session 推理

Coding 从现有的 Session 控制中预测当前和可用的水平。AppService 保留了所附会员和当前模型支票。GUI 请求返回的关卡之一并显示确认的值。

执行 Hello 仍然以默认的字节兼容。一个经过认证的执行客户端可以与 `sessionThinking: true` 回响规范的问候，等待一个相同的确认，然后附加。只有这种连接才能收到可选的 `thinking` 模型元数据，并在模型选择上发送 `thinkingLevel`。旧的宿主关闭了增强的交换机。HarnessGUI 重试，在同一启动预算内部的原始交换，在获得附着决定权之前。原交换机保留了双场模型结果和模型——只保留选择行为。

协议在 Coding 中保留了第解析级，并使用现有的模型选择决定权，并有明确的选入功能来保护严格的旧版解码器。

## 自动 GUI Session 标题

GUI-created 会话使用 `gui-new-` 和 `gui-default-` 连续性前缀。在成功执行和解后，未命名的会话可以使用首个用户消息的限定节选来安排背景标题请求。请求使用所选的模型和现有的制备的请求屏障，带有8秒的预算和无工具。

请求都把 Model 输入证据写到同一个会话记录上。实现在初等执行结算后开始标题准备，让初等执行立即公布结果。后续执行和模型选择等待任何进行中标题请求，所以他们的会话记录写入仍然排序。托管会话取消并加入标题任务在关闭。现存的元数据写入方通过状态事件坚持标题和信号快照读取器，不增加会话记录行。

空的会话显示 `New Session`。一旦第一个用户消息被录制，活化并恢复快照会显示一个最多 48 字符的单行预览，直到生成的标题被存储。如果标题代次失败，预览会仍然可见，下一次成功的执行可以再次尝试使用最初的第一个消息。

## 会话恢复契约

AppServer 保留客户端分帧和传输。Product 就绪状态投影保留了旧的 Ack 完成时间，谈判支持继续执行行为。

相关恢复契约 [ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md)，[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md)和 [ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)。该设计获接受并不意味着可写版本已具备发布条件或性能已达标。

## 设计目的

契约专用结构的 Product 端口绑定仍然是 AppHost 托管装配边缘的 A0.4 稳定同级模块负责型。它的 `ports.py` 模块只拥有 `AppServerSessionIdentityV1` 和通用 `AppServerProductPortsV1[Session, Work, Projection, Interaction]` 值。G11 的同级模块 `protocol` 软件包和 `client.py` 增加了客户端安全词汇，而没有使 AppServer 成为应用程序服务或服务端运行时。

绑定是不可变和生命周期无关的。通用参数保留可选外 AppHost 装配选择的确切结构端口；AppHost 既不定义也不引用其语义方法。绑定中没有通用的命令字典，`Any` 载荷，Product Runtime 句柄，关闭决定权，路径，凭据，监听器或传输对象。

## 职责边界

```text
AppService -> loushang.appserver.protocol
apphost.application -> loushang.appserver.client
apphost.hosted -> loushang.appserver.ports + AppHost attachment contracts
Product hosted profile -> Product public API + loushang.appserver.ports
Harnesstui Hosted Profile -> loushang.appserver.client + protocol
appserver.connection -> appserver.client + protocol + message ports
appserver.remote_client -> protocol + message ports
appserver.local -> native IO + record/auth + injected scope/stop ports

loushang.appserver -/-> AppService / AppHost / Harness / Hosting / Product / UI
AppHost core -/-> loushang.appserver
```

仅 AppHost 的 `apphost.hosted` 导入 `ports.py`。G11 的精确托管会话输入端口是 AppService 负责，因为它表示服务语义，而不是 AppHost 线程。G11 在不修改绑定器的情况下添加同级模块协议和客户端抽象。AppService 拥有具体语义协调及其进程内客户端实现。G14 连接边缘现在接受前台 stdio 生命周期和分帧。G16 的可选局部边缘现在组成认证和连接范围决定权。Product 构造真实的 Coding 部署而不反向导入；已安装的交互式终端只借用服务端口。交付记录链接是被接受的平台证据。G14 前台契约不变。

## 不变量

1. Session 标识被复制为绑定的 Product，连续性和 Session 标识符，不是准入或授权声明。
2. 需要 Session 和投影端口；Work 和交互端口是明确可选的。
3. 绑定没有关闭的方法。它的 AppHost 配置附着拥有适配器生命周期。
4. AppServer 从不导入 AppHost。可选的 AppHost 绑定器是外向的装配边缘。
5. G11 协议值和严格的编解码器不包含请求分发，监听器，认证，分帧，传输，AppService，守护进程或 Hosting 行为。

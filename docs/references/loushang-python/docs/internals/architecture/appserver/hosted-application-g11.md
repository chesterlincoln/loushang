# G11 · 进程内托管应用的端到端协作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/hosted-application-g11.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/appserver/hosted-application-g11.md)（机器辅助翻译）

## 结果与边界

G11 引入基础托管应用行为，保留默认 Product 路径且不增加外部监听器。显式构造的 Harnesstui Hosted Mux Profile 通过 `AppClient` 契约与进程内的 AppService 通信。AppService 协调具名 MuxSpace 及由 Product 管理的托管 Session。Coding 适配器展示了如何通过公共 Harness Session 控制接口接入 Product。

```text
explicit Harnesstui Hosted Mux Profile
  -> AppClient
  -> InProcessAppClient
  -> AppService
  -> Product-owned hosted Session adapter
  -> public Harness Session controls

default Coding TUI / Harnesstui Embedded Profile -> unchanged Current path
```

G11 不是一个 AppServer 运行时。`loushang.appserver.protocol` 拥有不可变客户端安全值和严格的编解码器，但没有套接字，连接，监听器，认证，分帧，字节缓冲区或进程生命周期。`InProcessAppClient` 是语义的适配器，不序列化它的调用。

G11 不为普通的会话激活 G10 Hosting 金丝雀，也不取代 G9.3 `RETAIN` 决策。它确立了语义应用程序，单独审查的 G12 前台 AppHost 和本地 IPC 适配器可能晚点传输。

## 需求

| ID | 要求 |
| --- | --- |
| `G11-R1-EXPLICIT-PROFILE` | 托管 Mux 构建是一个明确的库选择。输入 CLI/TUI/SDK 的使用和嵌入式配置从不导入，构造或发现 AppService。|
| `G11-R2-TYPED-CONTRACT` | 每个被接纳的操作，结果，事件，标识，游标，修订版本和错误都以封闭的不可变型代表。编解码器拒绝未知的版本，方法，字段，重复键，无效的标识符以及非无限或无约束的输入。|
| `G11-R3-IDENTITY-DOMAINS` | Product，连续性，Session，MuxSpace，成员，附着，请求，事件，交互，游标，修订版本和控制器代次仍然是不同的验证域。mux 名称是选择器，从不路径。|
| `G11-R4-PRODUCT-NEUTRAL-SERVICE` | AppService 只依赖 AppServer protocol/structural 端口，并注入托管会话端口。它的导入没有 Product，Harness，AppHost，Hosting，Harnesstui 或 TUI 实现。|
| `G11-R5-AGGREGATE-ISOLATION` | 成员关系变更序列化每 MuxSpace。整个 Product Session I/O 之间没有进程全局锁，也没有转弯。独立 MuxSpaces 和会话仍为并发。|
| `G11-R6-ATTACH-BARRIER` | 附加返回每个成员一个稳定的成员关系修订版本+一个权威 snapshot/cursor 对，然后在相应的游标之后只交付事件。并发成员关系变更生成一个带类型的重试，从不混合修订版本。|
| `G11-R7-BOUNDED-DELIVERY` | 每个挂接实例独享一个有容量上限的逻辑邮箱。关键消息溢出时，将该实例标记为落后，并要求获取新快照。不得因此阻塞 Product 事件源或其他挂接实例。 |
| `G11-R8-LIFECYCLE` | 分离只终止本次附着的投递并收回展示方的权限。移除成员和关闭 Session 是两个独立操作。关闭 mux 时先结束附着，再关闭其管理的 Session。关闭须有时限、幂等且可安全取消。|
| `G11-R9-PRODUCT-EDGE` | Coding 适配器使用公共 Harness Session 控制器加上不可变公共 AppHost Session 消息封装和明文 Product 标识。其投影客户端安全 snapshots/events，并曝光无 model/provider，定位器，工具实现，路径，凭据或生异常。|
| `G11-R10-PRESENTATION-ISOLATION` | Harnesstui 只拥有窗口选择，草稿，焦点，滚动状态，reducer/controller 行为和渲染投影。AppService 没有 TUI 状态；界面组件不执行服务或套接字 I/O。|
| `G11-R11-COMPATIBILITY` | Session 标识消息封装号和作用域事实号由 Product 解析器号保存。G11 测试 create/resume 选择用于 cwd 和 user-home 候选项，但不能使跨进程重新开始或降级声明。|
| `G11-R12-NO-AUTHORITY-EXPANSION` | 通过 G11 并不意味着支持 AppServer 监听、IPC、守护进程、Hosting 服务控制器、A0.5 启动器、更改默认负责方、删除 Current、多客户端接管，或在 AppHost 崩溃后恢复进行中的轮次。|

## 构成部分职责归属

| 组件 | 负责的事项 | 不得负责 |
| --- | --- | --- |
| `loushang.appserver.protocol` | 客户端安全值，版本，带类型的错误，严格 JSON 编解码器和模式固定 | 服务分发，Product 对象，listener/framing，生命周期 |
| `loushang.appserver.client` | 传输仅中性 AppClient 协议 | 套接字，重试，AppService 实现，Product 解析，呈现 |
| `loushang.appservice` | MuxSpace 注册表，每集协调，Session 负责方，逻辑 attachments/mailboxes，附加屏障 | 传输连接，Product 策略，AppHost 或 OS 进程生命周期，UI 状态 |
| `loushang.appservice.client` | 进程内 AppClient 语义适配器在一个注入的 AppService 上 | 序列化、监听器/分帧、Product 解析、呈现 |
| Product 托管适配器 | 公共 Product/Harness 端口，Product 特有投影，标识消息封装保护 | munx 策略，运输，AppHost 核心变化，演示文稿 |
| `loushang.harnesstui.mux` | 托管窗口状态，归约器，控制器，明确配置工厂 | Session 实现，AppService 构造、套接字、守护进程控制 |
| AppHost | 未来被接纳的 Product Session 端口和 AppService 的装配 | App 协议行为，mux 语义，Product 内部 |

## 依赖方向

```text
appserver.protocol -> Python standard library
appserver.client -> appserver.protocol
appservice -> appserver.protocol
appservice.client -> appservice + appserver.client
coding hosted adapter -> appserver.protocol + appservice.ports + public Harness + public AppHost contracts
harnesstui.mux -> appserver.client + appserver.protocol + Harnesstui/TUI presentation
future outer composition -> AppHost + AppService + Product adapter

appserver -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
appservice -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
Harness -/-> AppServer / AppService / AppHost / Harnesstui
Hosting -/-> AppServer / AppService / AppHost / Product / Harnesstui
```

准确的托管会话端口由 AppService 拥有，因为它表达了语义服务的 Product 要求。A0.4 的通用 `appserver.ports` 绑定仍为 AppHost 装配结构，不改用运行时 Session API。Coding 适配器是故意允许依赖 Product/Harness 接口和 AppService 端口的外缘。AppHost 核心保持不变。

## Mux 与 Session 模型

一个 AppService 实例只承认一个 `product_id`。它拥有许多被命名为 MuxSpaces。名字在服务实例里面是独一无二的。一个成员指出一个托管会话，一个托管会话在 G11. 中最多属于一个 MuxSpace 成员职位是毗连的，服务是拥有的。活动窗口，草稿，焦点，滚动和未读的呈现旗是由客户端负责的。

G11 支持显式执行 `create`、`list`、`read`、`attach`、`detach`、`close`、`member/open`、`member/close`、`session/snapshot`、`turn/start`、`turn/steer`、`turn/follow_up`、`turn/interrupt` 和 `interaction/respond`。重命名、重新排序、观察者、控制权接管、持久化事件回放、网络重试幂等性和跨 Product 空间暂缓实现。

### 附着初始化

1. 锁只选择选定的 MuxSpace 聚合并捕获其 revision/members。
2. 在曝光快照前保留附着及其定界邮箱。
3. 对于每个成员，获取 Session 负责方的当前 snapshot/cursor。
4. 校验成员关系修订版本不变，并以原子方式向调用方发布完整的初始化值。
5. 交付保留的事件，其游标严格上大于成员返回的游标。

如果没有历史，服务就会产生 `SnapshotRequired`。如果成员关系修订版本变更，它会提高 `RevisionConflict`。两者都无法被最佳部分附件隐藏。

## 生命周期与失败规则

- Session 解析器返回独立拥有的句柄；AppService 在检查快照或标识状态前采用句柄。
- 失败的成员开放在返回前补偿未公布的句柄。
- 注册表、MuxSpace 和逻辑挂接的准入及收尾状态在同一次原子提交中变更。Product 回调执行和所持句柄的收尾均在锁外完成。
- Product 回调和客户端回调在保持一个注册表或集合锁时从未被引用。
- 职责归属采用后取消在重新提出之前完成赔偿；不完整的清理是稳定的带类型的服务错误。
- Raw Product 异常被映射到稳定的错误码。路径，载荷，环境，凭据，提示词，模型输出和异常字符串在服务错误值中缺失。

## 威胁模型

| 威胁 | 控制 |
| --- | --- |
| 隐式激活托管模式 | 采用封闭的显式配置工厂，维护 Current 入口清单并检查导入边界 |
| identity/path 混淆 | 单独验证的 ID 类型和选择器语法；协议值中无路径字段 |
| 混合附件快照 | 修订版本隔离标记和快照屏障前储备 |
| Session 缓慢或废弃的客户端块 | 绑定无阻邮箱；滞后附着隔离 |
| 过期附着变更 Session | 每一次变更都检查附着标识和代次 |
| 重复或过期事件损坏状态 | 每 Session 游标和归约器次重复拒绝 |
| Product 失败漏水情况敏感信息 | 稳定闭合错误和客户端安全投影回调 |
| 取消漏水情况 Session/presenter 决定权 | 采用负责方，屏蔽补偿，依赖命令关闭 |
| 传输或守护进程决定权意外出现 | import/AST 保护机制拒绝套接字、子进程、Hosting 和监听器负责方 |
| 托管工作变更本地 TUI | 安装入口和嵌入式配置省略测试 |

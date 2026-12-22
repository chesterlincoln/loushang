# G13 · 托管应用的持久化与会话延续

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/durable-hosted-application-continuity-g13.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/durable-hosted-application-continuity-g13.md)（机器辅助翻译）

## 预期结果与基本边界

G13 使得 G12 应用程序状态在自有的进程消失后可以重建。一个明确选择的应用程序标识获得一个独有的连续性存储租约，坚持想要的命名-MuxSpace 和托管 Session 成员关系状态，并且可以通过通过当前的 AppHost 目录和规范 Session 标识负责方恢复每 Session，重建一个新鲜的 AppService。

```text
trusted composition root
  -> admitted continuity root + application identity + fresh owner epoch
  -> AppService continuity store
       -> exclusive application lease
       -> versioned desired coordination record
  -> current Product/AppHost generation
  -> recoverable G12 application
       -> restore hosted Sessions through canonical AppHost resume
       -> atomically publish MuxSpaces only after complete recovery
       -> accept normal in-process AppClient attachments
```

持久化记录是理想的应用协调，而不是一个序列化的实时运行时。它包含没有 Product 代次披针，进程标识，连接，附着，控制器租约，交付邮箱，事件游标，活动轮次，工具，审批，会话记录，提示词，模型输出，路径，凭据或对象关系图。Product/Harness 持久化仍然是恢复每个 Session 的真相。

G13 是真实背景部署被接受之前所需的连续性内核。它证明了零客户端保留和进程重建，但没有添加 AppServer 传输，监听器，守护进程启动器，服务控制器，安装的命令或默认负责方变更。未来的外部连接和守护进程配置可能会消耗这个精确的库边缘；它不能将连续性决定权移动到 Hosting 或 AppServer。

## 需求

| ID | 要求 |
| --- | --- |
| `G13-R1-EXPLICIT-CONTINUITY` | 连续性需要精确的有类型的激活，经过验证的应用程序标识，被注入的被接纳的存储 root/store 以及新鲜的不透明负责方时代。导入，省略，环境，当前目录，家园发现坚持记录，AppClient 创建，配置发现无法激活。|
| `G13-R2-ONE-WRITER-LEASE` | 完全一个实时的存储租约可能会变更一个应用程序记录。存储通过标识和负责方时代应用程序为运行时生命周期和隔离标记每 load/commit 持有 OS-released 独家锁。记录或 PID 绝不是实时的负责方的证明。|
| `G13-R3-DURABLE-SEMANTIC-STATE` | 记录只包含应用程序标识，Product 标识，记录修订版本，MuxSpace identities/names/revisions/order 以及正常化的托管会话 identity/title/scope 事实。附着，光标，控制器代次，瞬态错误和运行时对象被排除在外。|
| `G13-R4-COMMIT-BEFORE-PUBLISH` | Create/close MuxSpace 和 open/close 成员阶段1在发布相应的实时变更或成功之前，通过预期修订版本完成下一个记录和提交阶段。冲突或存储失败变更无可见实时状态；采用的 Product Session 得到补偿。|
| `G13-R5-CANONICAL-RECOVERY` | 恢复使用 `SessionOpenSpecV1`，承诺的 Session 标识和调用注入的 Product 解析器则达到 AppHost 规范恢复。它从不生成路径，直接打开一个定位器，重复使用一个恒定的 Product 代次或者在恢复无法使用时生成一个替换的 Session。|
| `G13-R6-ATOMIC-REHYDRATION` | 一个回收的 AppService 仍然未公布，直到所有记录结构被验证，每个 Session 负责方被采用，标识被检查，完整的 MuxSpace 关系图被组装。调用方在第一个副作用之前拥有一个已发布的恢复尝试负责方；任何失败保留持久化记录，并在该负责方上精确地限定可重试的清理债务。|
| `G13-R7-FRESH-LIVE-EPOCH` | 附着，控制器代次，邮箱，订阅，交付光标，交互和进行中操作总是在恢复之后新鲜的。过期启动前附着决定权无法变更新的运行时。|
| `G13-R8-SESSION-TRUTH` | G13 声明恢复只用于协调元数据和规范 Session 重新打开。Product/Harness 存储决定会话记录和 Session 恢复。主动轮次，工具，队列输入和审批结果没有声称在坠机中存活。|
| `G13-R9-MULTI-RECORD-ISOLATION` | 一个存储根目录可能包含数个独立的按键应用程序记录，但每个运行时会打开一个键，并完全承认一个 Product ID。没有引入全球实时应用程序管理器，跨产品 MuxSpace 或默认 Product 回退。|
| `G13-R10-ORDERED-SETTLEMENT` | 关闭隔离标记 application/AppService 准入，关闭实时服务 → AppHost → Product 负责方使用 G12 命令，然后释放连续性租约，同时保留记录重新开始。明确停用是一个单独的操作，它结算活负责方，比较和-wap 删除记录，然后释放租约。失败的先决条件保留了确切的债务；第二个应用程序实例无法提前获取键。|
| `G13-R11-BOUNDED-PRIVATE-STORAGE` | 具体 JSON 存储得到一个精确的根目录，创建私有状态交付物，使用边界严格的解码和原子替换，fsyncs 承诺内容，只暴露安全错误码，并且从未解决 cwd，home 或环境本身。腐败或不相容的记录失败时拒绝操作，并且不是隐含的覆写。|
| `G13-R12-NO-AUTHORITY-EXPANSION` | 通过 G13 给予 AppServer connection/listener/IPC，网络认证，Hosting process/service 控制，已分离的 OS 进程，安装托管路由，默认 profile/owner 变更，Current 删除，多客户端收购，实时轮次崩溃恢复或机器重启可用性声明。|

## 系统与组件边界

| 组件 | 负责的事项 | 不得负责 |
| --- | --- | --- |
| `loushang.appservice.continuity` | 不可变期望值状态值，严格的编解码器，store/lease 端口，准确的根目录 JSON 适配器和记录列出 | Product 代次、Session 存储、AppHost 路由、process/service 记录、附着或 UI |
| `loushang.appservice.runtime` | 选项提交打印协调之前，全或全恢复，进程本地实时 MuxSpace/Session 负责方 | 路径发现、文件锁机制、Product 查找、进程连续性或传输 |
| `loushang.apphost.continuity` 和私有 `integrations._continuity_preparation` 可选 G13 边 | 连续性激活，发布目录 preparation/recovery 尝试，共享固定尝试控制，租约生命周期和依赖排序收尾 | 记录模式、Product 恢复策略、Hosting、监听器或呈现 |
| Product 集成边 | 当前 Product 代次准入 + 规范恢复实现 | 通用连续性模式，max 策略，存储路径解析或守护进程控制 |
| Product/Harness Session 负责方 | 会话记录，Blob，Session 和执行恢复真理 | MuxSpace/应用注册表或存储租约 |
| AppServer | 未来 connection/listener 负责方 | 连续性存储、恢复编排或进程生命周期 |
| Hosting | 未来进程/服务机制 | 应用程序记录，AppService 恢复或 Session 真理 |

A179 将 Product 目录准备和应用程序恢复尝试保留在原实例上作为两个资源作用域。私有可选 `apphost.integrations._continuity_preparation` 执行准备作用域；其加号为负责方实例，`continuity` 则不导入。实际 Runtime，内尝试和共享的固定 open/close 控制仍保留在 `continuity` 中。Product 配置保留精确的请求准入，工作区就绪状态资格和 registration/resolver 构造。核心 `_ownership` 原始结算完成失败的建造；可选调用方明确提供原失败第一次借用任务加入。核心保留其标准库仅依赖边界，具体尝试均保留其原有的十四槽位和公开签名。现有的 application/continuity 模块预算和核心依赖边界保持不变。原有的私有核心 void-join 循环现在使用原始的 Foundation 取消直接通过共享关闭来保留原始。

持久化目录是理想记录的目录，而不是服务定位器或活应用程序注册表. “几个应用程序”是指一个被接纳的根目录下的几个孤立的持久化键。它不是指一个 AppService 坐标多个产品或一个进程 - Global 管理器拥有每个活应用程序。

## 依赖方向

```text
appservice.continuity -> appserver.protocol + standard library
appservice.runtime -> appservice.continuity + appserver.protocol
apphost.application -> apphost core + appservice + appserver.client
apphost.continuity -> apphost.application + appservice + appserver.client
Product recovery edge -> apphost.continuity + appservice.continuity + Product public ports

appservice.continuity -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
appservice.runtime -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
apphost.application -/-> Hosting / Product / Harness / Harnesstui / TUI
apphost.continuity -/-> Hosting / Product / Harness / Harnesstui / TUI
Hosting -/-> appservice / appserver / apphost / Product / UI
AppServer -/-> appservice.continuity / AppHost / Hosting / Product / UI
```

具体 JSON 适配器属于语义记录旁，因为它是唯一能理解模式的组件。接收装配外侧的根目录；它不创建导入 PlatformPaths 或创建新的 Global 状态策略。它使用标准库的 JSON 解码器，并带有精确的重复键钩子，因此 G13 不创建新的 AppService - 对 Foundation 依赖，仅用于编码方便。

## 标识与持久化记录

标识领域仍然各有不同：

| 标识 | 生命周期与权限 |
| --- | --- |
| `application_id` | 由信任的装配选择的稳定持久化记录键；安全选择器，永远不要路径 |
| `owner_epoch` | 新鲜的不透明写入方给一个购置的运行时生命周期装标识；未作为 Product 状态持续 |
| `record_revision` | 单声道递增修订版本对想要的协调状态的比较和扫描 |
| `generation_id` | 当前 AppHost 目录准入仅; 从来没有坚持或恢复 |
| `mux_space_id` / `member_id` | 记录应用中坚持稳定的预期协调标识 |
| `session_id` / `continuity_id` | 规范 Product Session 标识仅作为客户端安全值存在 |
| `attachment_id` / 控制器代次 | 新进程本地决定权；从来没有坚持过 |

概念范围记录：

```text
ApplicationContinuityRecordV1
  application_id
  product_id
  record_revision
  mux_spaces[]
    mux_space_id, name, revision
    members[]
      member_id, title, position
      SessionIdentityV1
```

G13 中没有单独的持久化 Session 表，因为每个支持的活托管会话都完全属于一个 MuxSpace。现有的 G11 `close_member(close_session=False)` 行为仅对进程本地配置有效。启用连续性的服务会拒绝这种不能持久化且会留下孤立对象的操作，并返回稳定的“不支持该操作”错误；调用方要么保留成员关系，要么关闭 Session。这可以防止持久化记录沉默地失去拥有的 Session。

## 存储与写入方隔离契约

存储通过精确的 ID 应用和新鲜的负责方时代打开一个 `ApplicationContinuityLeaseV1`。具体文件适配器：

1. 缺勤时用私有目录权限创建已接收的根目录；
2. 打开一个确定性锁交付物而不跟随符号链接；
3. 获得租约持有的非阻塞 OS 咨询锁，直至关闭；
4. 最多装入一个严格的记录并验证其应用键；
5. 提交仅当 `expected_revision` 与当前记录匹配时；
6. 写一个相同的目录私有临时，刷新缓冲区和 fsyncs 它，以原子方式取代记录，然后在支持的地方将目录合成；与
7. 保留不兼容或腐败的记录，不变。

实时互斥由 OS 锁保证，进程退出时自动释放。锁文件内容不承担互斥职责。锁交付物型机车可能仍保留。并联根目录，记录，锁和临时目标失败时拒绝操作。适配器从未通过公共错误打印根目录或嵌入异常文本。

一个根目录可以列出一组限值有效的应用摘要，用于未来的控制层面呈现。列表创建为无租约，激活，就绪状态或进程声明。腐败的条目使得这个准确的键无法使用，无法静默隐藏或重写另一个键。

删除一个记录只能通过准确的获得的租约和预期的修订版本获得。普通的关闭从不删除。明确停用首先结算所有活应用程序负责方，然后删除匹配的记录，然后释放租约。失败的删除保留租约和重试债务；删除前的崩溃保守地离开记录可回收。

## 变更事务

用于连续性辅助变种：

```text
validate request and current live revision
  -> acquire/adopt any new Product Session owner
  -> stage complete next immutable coordination record
  -> lease.commit(expected_revision, next_record)
  -> publish live dictionaries/member order/revision
  -> settle invalidated attachments
  -> return success
```

存储 I/O 和实时发布运行在一个服务协调边界内部，但是没有 Product 回调运行，而那个边界是持有的。提交后的一个取消加入自有的提交，并在传播前完成匹配的实时发布。提交叶前的失败，活状态不变。采用新打开的 Session 后，失败在返回前关闭 Session；不完整的清理作为现有的 AppService 清理债务保留。

关闭变更提交释放 Product Session 负责方前移除路由决定权的记录。如果负责方清理随后失败，记录仍然正确表示 Session 已经无法通过 AppService 恢复，而同一种实时的运行时保留了清理债务。重新启动不会重现明确关闭的 Session。

## 恢复与发布

1. 在第一个副作用之前公布一个由调用方负责的恢复尝试负责方。
2. 在创建 AppService 之前获取租约的准确应用，并将其采用为尝试。
3. 严格加载和验证记录，Product ID 和所有基本件。
4. 承认当前 Product/AppHost 代次；记录用品没有代次标识。
5. 恢复每个成员 Session 通过注入解析器，使用全部承诺的 identity/scope 事实和 `session_id`。
6. 采用和标识在检查下一个发布边界前检查每个返回的 Session。
7. 将私有 MuxSpace/member/session 负责方与承诺稳定的 IDs 和修订版本集合起来。
8. 仅在完整的关系图存在后才公布接受 AppService 的。
9. 客户端执行新鲜的正常附着，并接收新的附着和控制器决定权加上当前快照。

如果没有记录或 Session，则整个应用程序恢复失败时拒绝操作。每个被采纳的负责方在限定预算下的逆向收购订单中关闭。已公布的尝试仍有未清偿的债务，租约仍被扣留；清理完成后，租约发布，且无变化的记录可供后期清理的重试使用。G13 不会部分省略一个失败的成员或签发替换 Session。

## 生命周期与失败语义

```text
construct/recover
  acquire continuity lease
  -> build current Product/AppHost graph
  -> load and rehydrate AppService
  -> publish recoverable application

normal zero-client period
  detach attachment only
  -> MuxSpaces and Sessions remain live
  -> committed desired record remains unchanged

shutdown/restart
  fence application admission
  -> AppService close (record retained)
  -> AppHost shutdown
  -> Product factory cleanup
  -> continuity lease close

explicit desired-state deletion
  mux/member close commits removal
  -> live owner cleanup

explicit application retirement
  settle Service -> AppHost -> Product
  -> compare-and-swap delete the application record
  -> continuity lease close
```

包装器保留了单一可重试的关闭任务和负责方——特定阶段债务。取消加入每一个被采用的清理。租约在服务，AppHost 或 Product 清理尚未解决时从未发行，使得一个新的进程无法恢复状态，而旧的负责方可能仍然影响它。

## 威胁模型

| 威胁 | 控制 |
| --- | --- |
| 持续记录激活托管模式 | 准确 G13 激活和调用方 -- -- 提供 key/store 应用程序；记录为惰性事实 |
| 2个进程变更一个应用程序 | 生命周期 OS 锁加 application/epoch/revision 围栏 |
| 过期 Product 代次已复活 | 代次不包括在记录中；当前 AppHost 准入和规范恢复重运行 |
| 部分恢复发布短线的 munx | 全水或无水的私有补液和逆清理 |
| 存储失败变化的实时和持久化状态 | 预期修订版本提交在可见的发布之前 |
| 崩溃恢复发明活动执行 | 明确排除 Turn/tool/Approval/mailbox 状态；Product Session 是唯一的恢复真理 |
| 持久化记录成为 path/service 定位器 | 安全应用选择器; 精确根目录注入的; 记录无端点或路径 |
| 已分离的客户端意外关闭工作 | 解析为附着仅产生无持久化变更 |
| 已回收的旧附件控制器运行时 | 附接关系及其代次不持久化，必须重新附接 |
| “多应用注册表”成为全球服务定位器 | 仅隔离记录；每运行时有一个 key/Product；无实时的管理器或回退 |
| 文件腐败被覆盖 | 严格绑定解码，稳定失败和未变的腐败交付物 |
| 连续性拖动守护进程决定权 | import/entrypoint 保护机制禁止 AppServer 传输，Hosting 并安装路由 |

## 逻辑工作区与 Transcript 归属

AppHost 的
Canonical Catalog 同时持有按路径和按逻辑工作区索引的子 Catalog。注册加载、默认
路径查询、工作区变更、历史删除及关闭继续通过原 Workspace Registry 和 Transcript
组件执行。按路径和按 ID 的检查使用同一个工作区结果投影。

AppService 继续串行化客户端工作区请求，并在带历史删除前结算已挂接的 Session。
AppHost 只从已登记的 scope 枚举历史，在原 Transcript 维护权限内执行清理，再关闭
子 Catalog 并退出登记。Coding 继续选择实际 Transcript 构造器、平台存储布局、执行
路径、模型与 Mux 命名。原存储路径、协议字段及历史 ID 保持兼容。

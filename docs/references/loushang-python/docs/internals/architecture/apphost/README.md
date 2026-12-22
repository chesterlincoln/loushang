# AppHost 应用宿主架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/README.md)（机器辅助翻译）

## 会话恢复契约

AppHost 保留唯一的规范 Product 绑定，以及负责最终关闭该绑定的对象。恢复就绪情况属于该绑定内的 Product 内部状态。

相关恢复契约 [ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md)，[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md)和 [ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)。该设计获接受并不意味着可写版本已具备发布条件或性能已达标。

## 适用范围

AppHost 是进程内的装配根，负责装配已获准的 Product，且不依赖特定的 Product。它为逻辑上的平台宿主指定唯一的物理归属，Harness、Hosting、AppServer、AppService 和各具体 Product 之间仍保持独立。

AppHost 是与其他模块平级的架构范围，初期仍随 `loushang` 主包分发。只有出现独立需求，并在后续作出打包决策后，才会单独分发。

## 组件装配

1. 不可变的已准入 Product 与配置目录，以及显式路由器；
2. 与请求绑定并固定修订版本的 Session 候选项路由，以及由 Product 负责的显式兼容性导入；
3. 每个 Session 标识只对应一个存活的规范 Product Runtime 绑定；
4. 独立的嵌入式交付配置装配；
5. 可选的托管适配器和序列化启动适配器。

A203 将完整的共享客户端连接配置交由现有的可选组件 `client_preferences` 管理，并复用 Harness Config 原有的原子写入器。偏好设置的 SQLite 表和连接 JSON 文件的串行化锁仍各自沿用原有协议。Code 保留请求与平台策略以及公共接口的再导出。此项变更不新增核心外观接口，也不负责构造运行时。详见 [已接受连接状态设计](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/client-connection-state-convergence.md)。

A205 在可选集成组件内统一处理同一个受管命令对象的运行、关闭、探测和原生资源退役。实际 I/O 仍由现有的受管组件负责。Code 保留资格判断、选择、展示及 UI 和 Runner 绑定。不新增核心外观接口、命令实例或 Task 引擎。详见 [受管生命周期设计](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/managed-command-lifecycle-convergence.md)。

## 负责的事项

- AppHost Product/profile 契约词汇；
- 不可变接纳目录投影和明确 Product 路由；
- 规范进程本地 Product Runtime 绑定标识和生命周期；
- 部署配置选择和绑定；
- 进程级准入围栏和排序 Product Runtime 释放；
- 当单独接受时，可选择向外 hosted/launcher 适配器。

## 不负责的事项

- Product 内核、Product 策略、提示词、工具、资源或呈现；
- Harness Runtime 配置，能力，Plugin，Session，Transcript，Blob，Work，策略，审批或 Sandbox 执行；
- cwd，家用，`$LOUSHANG_HOME`，Session 存储或文件系统发现；
- AppServer 监听器，传输，连接，认证或分帧；
- AppService 成员关系，订阅，介绍者或集合语义；
- Hosting 进程，端点，封装或服务实例机制；
- UI 渲染，clipboard/image 捕获，日志，痕迹或制品存储；或
- 隐含的 Product 选择或相同尝试负责方回退。

## 依赖边界

```text
Product package integration -> AppHost contracts
AppHost core -> Python standard library

Coding G8 integration -> AppHost public facade + Coding/Harness Worker values

AppHost catalog/router -> AppHost contracts + injected Product ports
A0.3 embedded profile -> AppHost contracts + injected Product/profile ports
A0.4 hosted binder -> AppHost contracts + AppServer structural port bundle
future launcher -> AppHost serialized values + Hosting contracts

AppHost optional Harness integration -> public Harness owner + AppHost contracts
Hosting / AppServer / AppService -/-> AppHost
AppHost core -/-> Harness / Hosting / AppServer / AppService / concrete Product
AppHost optional application -> AppService + AppServer client contract
```

可选边缘不能仅仅为了方便而通过核心外观接口引入。具体产品导入只在信任的外装配中出现，在 Product/OEM 准入之后，从未通过衍生的模块名称出现。

## 核心不变量

1. 每个路由都带有明确的 `product_id`；AppHost 从不猜测或悄悄倒回。
2. 一个 Session 标识消息封装是路由输入，而不是决定权。选定的 Product 验证了工厂副作用之前最后声明的候选项和连续性。新会话从一个明确的 Product 请求开始，规范 Session 负责方签发和原子地确定它们的标识。
3. AppHost 接收无路径候选项引用。发现负责方选择 cwd/user - 全球作用域，并保留准确的来源修订版本。
4. 创建和恢复有不同的第一个线性化点。恢复的完整绑定键来源于注册表查找之前的消息封装。创建先查看已有的幂等性记录。如果缺席，它会固定明显的 Product，并进行创建如果缺席；然后是分支在新发现的键上。若已有兼容的绑定，则关闭所有临时固定句柄，只加入该绑定保留的代次；栅栏绑定失败；只有缺席的绑定可以使用当前兼容的标注 validate/build。
5. 目录代次为不可变。替换隔离标记新针，而老 Session 绑定则保留其准确的 admission/content 代次。
6. Product 标识和交付配置为正交形。
7. 一个活绑定拥有一个 Product Runtime，一个 `(product_id, continuity_id, session_id)` 键；profile/mux 附着在不持有所有权的配置视图上是租约，而不是运行时负责方。
8. Python 工厂和 Live 句柄从不跨越进程边界。
9. 清理证据是负责方特有：Product 拆卸，AppServer 排水，Hosting 进程退出和持久化 Session 持久化不能相互合成。
10. A0.1 只执行校验。A0.2 只能调用准入、Session 候选项、Product 校验器、导入商和清理端口；它从不引用 Product 工厂或配置工厂。只有 A0.3 的私有运行时路径可以引用它们。
11. 可选 Harness 集成从外装配接收到准确的来源绑定。它从未从 cwd/home 作用域中获取路径，将候选项令牌作为路径来对待或者创建第二个 Session 指数。
12. 由 Coding 负责的 G8 适配器加入 PLC9C5 Product/native Worker 激活到 AppHost 不将 Worker 策略移动到 AppHost；路由仍为默认不启用。
13. 可选的 Harness 集成封存最多为 8 MiB，来自一个不跟随描述符。它只接受一个不变的 pre/post 完整 stat 快照，并声称读取使用不可变字节而不是描述符或路径。
14. 未发布对象的清理失败时，Router 仍负责清理并可重试。`settle_pending_cleanup` 和 Router 关闭流程都会等待同一次清理完成，且不向外暴露负责方。
15. 可选 Harness 集成独立隔离标记其自己的调用并采用投影校验之前的每个原始规范候选项。被拒绝的返回仍为适配器负责，直到 `settle_pending_cleanup` 或适配器关闭加入其成功的收尾；路由器不需要观察原始返回。
16. POSIX 描述符负责方在拨打 `close(2)` 前放弃其描述符号码。后副作用或其他模棱两可的近错误被记录为清理证据，但该整数从未被重试，因为内核可能已经释放并重新使用。
17. 规范委派为默认不启用，以8个并发提供商调用为界。在开始另一个调用之前，适配器排出以前未公布的待清理事项；未解决的债务拒绝提供商运行之前的调用。隔离标记和极限约束合在一起，保留了不正确的原始负责方而不削弱采用前校验。
18. 现有的活键只能通过其保留的代次绑定来验证和附加。目录替换不能重定向到新的校验器，运行时工厂或配置工厂上。
19. 先关闭 Runtime，再释放其 Product 与配置所属代次的资源包。依赖方未关闭时，必须阻止其所有前置依赖被释放。重试从未完成的清理项继续，不得假定资源已释放。
20. A0.4 搭载由 AppServer 负责的带类型的结构端口，但不搭载调用。端口行为，逻辑解析，协议，监听器和传输职责归属仍保留在 AppHost 之外。
21. 主提升，明文路由激活，省略负责方变更和 Current 负责方删除分别是决策。没有从另一个假设，有效的 G9 保留决策可能保留 Current。
22. G10 只能通过精确安装的金丝雀命令激活。它的 ephemeral 标识不能读写用户会话，成功的金丝雀也不能授权普通的会话迁移或 Current 删除。
23. G12 托管创建在现有的创建-if-absent 请求中带有可选请求的连续性和发现作用域。路由器在 Product 工厂副作用之前对规范投影进行核对；省略字段的调用方保留 A0 创建契约。
24. 可选的 G12 应用组件先阻止 AppService 接收新操作并将其关闭，再关闭 AppHost Runtime，最后清理 Product 工厂构造期间遗留的资源。核心外观接口不包含该组件，接入它也不会获得对传输层或进程的控制权。

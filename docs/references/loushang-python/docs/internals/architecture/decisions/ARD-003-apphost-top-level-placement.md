# ARD-003：AppHost 的顶层位置及契约边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md)

## 背景

当前产品专用的入口负责装配 Product 选择、Harness 运行时构建、呈现及最终释放。Product 术语表已定义一个逻辑上的 Platform Host，但没有物理职责方提供跨 Product 的目录、显式路由、限定作用域的 Product Runtime 生命周期或部署配置装配。将该职责放在 Harness 中，会使可复用的执行基础层负责 Product 拓扑关系。将它放在 Coding 中，会使同级 Product 依赖第一个 Product。

在本决策获得接受时，Hosting H0--H6.4 提供了产品无关的本地进程及子会话机制，而 AppServer 和 AppService 是独立提出的同级模块。Hosting 有意不选择 Product、不解释 Session，也不负责应用协议。此后 G11 已实现同级的进程内 AppServer 契约及 AppService 语义，而没有改变本项决策：AppHost 仍是进程内的 Product 装配根，不是另一套执行、传输、持久化或操作系统托管子系统。

## 设计决策

### 1. 将 `apphost` 建立为顶层架构范围

AppHost 是现有逻辑 Platform Host 角色的物理职责方。它负责已获准的不可变 Product 目录、显式 Product 路由、每个 Session 的规范化 Product Runtime 绑定、部署配置选择及进程级关闭顺序。

```text
Product packages -> AppHost contracts
AppHost -> Harness public Product/runtime mechanisms
AppHost core -/-> concrete Products / AppServer / Hosting / UI frameworks

optional apphost.hosted -> AppServer structural Product ports
optional apphost.launcher -> Hosting serialized process contracts
```

所有到达 AppHost 的创建、打开、恢复或迁移请求都明确标识一个 Product。OEM 或客户端配置可以在调用前选择该值；AppHost 没有隐式 Product 回退。

### 2. 保持 Product 标识与交付配置正交

Product 描述符或工厂标识领域语义。Host/Presentation Profile Plugin 标识获准的交付形式，例如嵌入式 TUI、桌面端、WebUI 或远程客户端。多个配置可以绑定一个 Product，一个配置也可以支持多个 Product，而不改变 Product 标识。

### 3. 复用规范化的 Session 与 Harness 职责方

AppHost 使用不包含路径且有界的 Session 标识及目录端口。规范化的 Session 职责方原子地持久化通用的 Session Identity Envelope；Harness 发现适配器选择当前工作目录及用户全局来源，并保留它们的精确修订版本。AppHost 既不推导根目录，也不打开 Session 文件。创建时，规范化的 Session 职责方根据显式 Product 请求生成并原子地建立通用标识。创建或恢复时，由 Product 负责的候选校验器在其工厂运行前，只接收最终认领的不透明候选。旧数据导入是显式的、先复制的、由 Product 负责的，且绝不修改来源。

### 4. 负责唯一的规范化实时绑定，而非 Product 内部细节

未来实时注册表针对每个 `(product_id, continuity_id, session_id)` 拥有唯一的作用域内 Product Runtime 绑定。并发的配置或具名 mux 附着通过租约共享这一绑定。AppHost 不重新构建 Capability、Plugin、Resource、Transcript、Work 或 Product 运行时图；Product 工厂装配既有职责方，并返回狭窄的作用域内句柄。

### 5. 将可选的托管及进程边缘放在核心之外

AppHost 核心既不导入 AppServer，也不导入 Hosting。托管绑定器可以使用 AppServer 的结构化 Product 端口，外层启动器只能使用序列化的 Hosting 契约。Python 工厂、运行时句柄、Session 定位器和 AppService 对象绝不跨越进程边界。

### 6. 可选适配器

托管适配器与启动器适配器可以独立选择。

A0 中的任何功能切片均不激活 PLC9C5 原生 Worker 路由。Product/原生 Worker 的激活仍属于独立评审的 Product/Harness 决策；所有新的 AppHost 路径在各自通过退出关卡之前均不装配。

## 影响与取舍

### 收益

- 一个中立职责方可以路由多个 Product 包，而无需导入它们；
- 嵌入式用法不会引入 AppServer 或 Hosting 依赖；
- Session 恢复在调用 Product 特有的解析逻辑前选择 Product；
- 配置及具名 mux 附着不能重复建立 Product Runtime 的职责归属；
- 可选的托管边缘与启动器边缘保持为可替换的边界适配器。

### 成本与风险

- 必须维护一个新的顶层包及架构范围；
- 目录代次、候选修订、附着及关闭之间的竞态，需要在 A0.2/A0.3 之前提供明确的生命周期证据；
- Product 注册是可信的进程内装配，而不是导入时发现，因此外层装配仍然负责准入；
- AppHost 不能根据进程退出推断 Product 已成功清理，也不能根据 Product 就绪推断进程已得到隔离约束。

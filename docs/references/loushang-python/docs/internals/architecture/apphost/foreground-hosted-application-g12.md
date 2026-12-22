# G12 · 前台托管应用

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/foreground-hosted-application-g12.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/foreground-hosted-application-g12.md)（机器辅助翻译）

## 预期结果与基本边界

G12 首次把 G11 的应用语义与 AppHost 组合起来。调用方为一个已获准的 Product 代次显式构造一个在当前进程前台运行的托管应用。该应用管理一个 AppService 和一个 AppHost Runtime。所有托管 Session 都通过 AppHost 的规范路由和活动绑定注册表创建或恢复。返回的 AppClient 可以驱动现有的 Harnesstui Hosted Mux Profile，双方均无须了解对方的实现。

```text
explicit caller
  -> Coding hosted-application edge
       -> admitted foreground Coding Product factory
       -> AppHost catalog/runtime and canonical Session routing
       -> optional apphost.application lifecycle owner
            -> AppService
            -> InProcessAppClient

Harnesstui Hosted Mux Profile -> AppClient only
default Coding CLI / TUI / SDK -> unchanged Current path
```

最小实用的 G12 路径为前台，在进程中。它引入了无套接字，监听器，认证，分帧，守护进程，服务实例控制器，Hosting 进程，背景负责方或安装托管命令。这些属于单独接受的继任者。这种分离证明了传输和进程存活之前的语义装配和负责方收尾增加了新的失败域。

## 需求

| ID | 要求 |
| --- | --- |
| `G12-R1-EXPLICIT-FOREGROUND` | 架构需要精确的带类型的激活值。导入，省略，环境，平台持续状态，AppClient 创建，配置发现无法激活。|
| `G12-R2-ONE-PRODUCT-GENERATION` | 一份托管应用只受理一份 `product_id` 和一份不可变目录代次申请。每个活 Session 通过它的 AppHost 绑定保留该代次；没有请求可以重新瞄准它。|
| `G12-R3-APPHOST-ROUTING` | AppService 的 Coding 解析器映射 create/resume 到 AppHost create/resume。后向兼容的 AppHost 创建请求将可选请求的连续性和发现作用域带入规范创建-if-缺席的意向，路由器在 Product 工厂副作用之前同时验证。解析器收到一个规范无路径的 Session identity/catalog 端口，从未获得 cwd/home 路径，从未打开一个定位器，并拒绝模棱两可或错配的标识。|
| `G12-R4-FOREGROUND-PRODUCT` | Coding 的 G12 Product 工厂从最终打开的 AppHost 候选项中创建了一个独立拥有的前身托管会话绑定。它既不选择也不使用导入 Hosting，也不重复使用 G9/G10 Worker 金丝雀负责方。|
| `G12-R5-LEASE-OWNERSHIP` | AppService 拥有一个托管会话包装器；包装器拥有一个 AppHost 配置租约，并关闭了 AppHost Session 绑定的准确位置。借用的 Product 端口从未超过 AppHost 获得过决定权的接近。|
| `G12-R6-ORDERED-SHUTDOWN` | 关闭时先禁止应用和 AppService 接受新操作，然后依次关闭 AppService 的附着和 Session、关闭 AppHost Runtime、清理 Product 工厂构造期间遗留的资源。前置事项未解决时，绝不进入下一阶段。 |
| `G12-R7-RETRYABLE-CLEANUP` | 架构，请求，取消和关闭的失败保留了确切的负责方——特定的待清理事项。关闭为幂等的可重试；取消在传播前加入被采用的清理。|
| `G12-R8-CLIENT-ONLY-PRESENTATION` | Harnesstui 只消耗 `AppClientV1` 和协议值。AppHost 和 Coding 不导入 Harnesstui，Harnesstui 不导入 AppHost，AppService，Product 或 Harness。|
| `G12-R10-SCOPE-COMPATIBILITY` | 规范 cwd 和用户家 create/resume 保存 Product，连续性，Session，作用域和作用域指纹。旧版候选项仍然是迁移需要，被 G12 拒绝，而不是路径打开。|
| `G12-R12-NO-AUTHORITY-EXPANSION` | 通过 G12 并不意味着支持 AppServer 监听、本地 IPC、认证、守护进程连续性、Hosting 服务控制、已安装的托管路由、修改默认配置或负责方、删除 Current、多客户端接管或 AppHost 崩溃恢复。 |

## 组件和系统边界

| 组件 | 负责的事项 | 不得负责 |
| --- | --- | --- |
| `loushang.apphost.application` | 选项进程本地 service/runtime 装配，应用程序准入隔离标记，密报和依赖顺序 | App 协议行为，Product 构造策略，传输，监听器，OS 进程或呈现 |
| AppHost 核心 | 目录，路由，规范实时 Product 绑定，配置租约和运行时关闭 | AppService 语义，Product 内部，Session 存储根目录或 UI |
| `loushang.appservice` | 命名为 mux，逻辑附着，托管会话职责归属和边框交付 | AppHost 路由、Product 选择、传输或进程生命周期 |
| `loushang.coding.hosted.application` | 明确前台 Product registration/factory，AppHost - 后置解析器，规范作用域映射和 Coding 绑定校验 | mux 策略，通用 AppHost 核心，Harnesstui 状态，传输或 Hosting |
| `loushang.coding.appservice_adapter` | 产品特有 Session 控制/投影适配器 | AppHost 路由，穆克斯注册表或进程生命周期键 |
| `loushang.harnesstui.mux` | 客户端托管呈现和附着控制器 | 服务构造，Product/session 职责归属或 AppHost 关闭 |

`apphost.application` 是一个可选的外缘，不是依赖自由的 AppHost 核心外观接口的一部分。它可以导入 AppService 和 AppServer 的客户端契约；`apphost.__init__`，契约，目录，路由器和运行时仍为独立。具体产品注册仍保留在 Product 软件包中。这保持了常见的生命周期策略可重复使用，同时将 Product 语义保留在 AppHost 之外。

## 依赖方向

```text
apphost core -> Python standard library
apphost.application -> apphost runtime/contracts + appservice + appserver.client
appservice -> appserver.protocol
coding.hosted_application -> apphost public modules + appservice ports + coding.appservice_adapter
coding.appservice_adapter -> appserver.protocol + appservice ports + public Harness Session controls
harnesstui.mux -> appserver.client + appserver.protocol

apphost core -/-> AppService / AppServer protocol / Coding / Harness / Hosting / UI
apphost.application -/-> Coding / Harness / Hosting / Harnesstui / TUI
appservice -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
coding.hosted_application -/-> Hosting / Harnesstui / TUI / AppServer transport
harnesstui.mux -/-> AppHost / AppService / Coding / Harness / Hosting
```

## 标识与路由

AppService 供应一个 `SessionOpenSpecV1`。Coding 解析器映射了它的作用域，但没有得出文件系统路径：

| 应用契约作用域 | AppHost 发现范围 |
| --- | --- |
| `cwd` | `CURRENT_DIRECTORY` |
| `user_home` | `USER_GLOBAL_CANONICAL` |

恢复，解析器则要求注入的规范目录在作用域中精确的绑定列表。它精确选择一个规范投影，其消息封装匹配 Product，连续性和 Session 标识，然后通过不透明候选项引用到 AppHost。未找到零匹配点；多个比对或任何相同的——Session 不匹配是模棱两可的和失败时拒绝操作。`MIGRATION_REQUIRED` 投影从未被 G12. 打开

对于创建，解析器赋予 AppHost 一个明确的 Product，创建者作用域令牌，新鲜的操作标识，请求连续性标识和请求发现作用域。后两个字段是对 `SessionCreateRequestV1` 的可选添加，因此现有的嵌入式调用方保留了它们的契约。规范负责方在现有的创建-if-absent 意图内接收它们，签发和建立标识，AppHost 路由器在 Product 工厂副作用前验证生成的规范投影。附着之后，Coding 边缘在发布之前也验证了 Product，连续性，Session，作用域和作用域指纹。错配被关闭，从不重写或静默接受。

无协议值包含一个路径，提供商实现，定位器令牌，候选项引用，准入租约或 Product 运行时句柄。

## 职责归属与生命周期

### 构建

1. 验证显式激活，并全部注入端口而无副作用。
2. 承认一个不可变 Product/profile 目录代次。
3. 在同一规范 Session 负责方上构造一个 AppHost Runtime。
4. 构造以 AppHost 为后端的 Coding 解析器和一个 AppService。
5. 发布一个 `HostedApplicationRuntimeV1` 及其不持有所有权的 AppClient。

在检查前，每个有效的步骤都采用。构建失败后按逆依赖顺序关闭，并在原负责方内保留未偿债务。

### Session 打开

1. 检查应用程序和 AppService 准入。
2. 解析器执行规范创建或定界恢复选择。
3. AppHost 将精确的 Product 代次标定，创建或加入一个实时的绑定，并附加托管配置。
4. Coding 验证借来的托管绑定并包扎 AppHost 租约。
5. AppService 采用 snapshot/subscription 前的包装，仅在现有原子屏障后公布成员。

关闭包装器首先关闭配置租约，然后要求 AppHost 关闭准确的绑定键。如果阶段中任何一个失败，包装器保留相应的债务，并且从阶段保留一个后期关闭的重试。

### 应用关闭

```text
fence application admission
  -> AppService.close()
       -> settle logical attachments
       -> close every hosted Session wrapper
            -> close AppHost profile lease
            -> close exact AppHost Session binding
  -> AppHostRuntime.shutdown(budget)
  -> foreground Coding Product factory.close()
```

如果一个先决条件阶段的出局或失败，则后期阶段不会声明成功。贴近的报告只列出了稳定的阶段和布尔。它不包含路径，提示词，事件，异常，候选项引用或 Product 对象。

## 威胁模型

| 威胁 | 控制 |
| --- | --- |
| G12 成为 Current 的隐含替换 | 明确激活类型，库存 v5，安装入口省略保护机制 |
| AppService 绕过 AppHost 并直接打开 Product 状态 | 精确的解析器依赖加上端对端的路由证据 |
| cwd/home 标识变成路径能力 | 已关闭范围映射; 无路径候选项引用留在 AppHost 内 |
| 目录替换重瞄准一个实时的托管会话 | AppHost live 绑定保留了获准的准确代次 |
| AppService 关闭泄漏 Product 运行时负责方 | 托管包装器拥有租约外加精确的关闭会话决定权；命令可重试的关闭 |
| 失败的配置绑定销毁借用的 Product 状态 | 配置租约只拥有其附着；Product 运行时仍为 AppHost 所属 |
| 传输或守护进程决定权通过方便码到达 | AST 拒绝列表用于套接字，子进程，Hosting，监听器并安装了路由 |
| Harnesstui 收益 service/process 决定权 | 客户端专用导入和构造保护机制 |
| 原始 Product 失败泄漏到客户端中 | 已存在的 G11 稳定错误映射和绑定的 G12 密报 |

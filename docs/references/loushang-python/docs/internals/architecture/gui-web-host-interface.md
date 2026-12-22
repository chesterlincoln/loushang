# GUI 与 Web 共用的宿主适配器

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/gui-web-host-interface.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/gui-web-host-interface.md)（机器辅助翻译）

Tauri 在进程内分发本地请求。独立的 Rust Web 监听器只在回环地址接收浏览器请求。两者都通过 `gui/app-client` 建立现有的 AppServer 认证连接。AppHost 管理 Workspace 路径、Mux 创建与配置以及 Session 执行。宿主的启动和停止由独立的服务管理器负责。

## 托盘集成契约

TypeScript 入口为 `gui/src/client/hostApi.ts` 中的 `sharedSettings<T>(request)`，原生入口为 `invoke("client_settings", { request })`。Rust 实现位于 `gui/src-tauri/src/client_settings.rs`，访问本地目标时复用共享的 Rust AppServer 客户端。所有返回结果都不得包含提供商凭据。本地 Web 访问无须登录令牌。

### 列出已保存的连接

请求: `{"operation":"connections/list"}`。

响应：

```json
{"selectedId":"local","connections":[{"id":"local","name":"Local","kind":"local","selected":true,"webUrl":"http://127.0.0.1:1422"},{"id":"office","name":"Office","kind":"remote","selected":false,"webUrl":"https://host.example"}]}
```

`local` 为保留值，始终表示本机。列举连接不会启动宿主或适配器。配置为动态分配的本地端口可以先使用 `webUrl: null`，直至适配器启动并发布 `state/web/endpoint.json`。托盘应按当前语言显示本地连接名称。

### 选择连接

请求为 `{"operation":"connections/select","connectionId":"office"}`，返回更新后的列表。只能选择 `connections.json` 中已有的条目。选择操作不会停止原宿主，也不会启动新选中的宿主。选定连接后应重新创建 UI 客户端，不得复用绑定到上一条连接的客户端。

### 查询或管理未选中的指定宿主

```json
{"operation":"host/request","connectionId":"office","request":{"operation":"environment"}}
```

环境响应包括 `supported`，`workspace` 和 `connections`。为生命周期操作：

```json
{"operation":"host/request","connectionId":"office","request":{"operation":"manage","action":"status"}}
```

本地适配器句柄 `status` 和 `connect` 通过测试配置的 AppServer 连接。响应号携带服务实例号及其可用性。列兵记录路径和凭据留在 Rust 内。独立宿主服务管理器拥有开始，停止和重启。

### 正常选中的连接

`environment`，`preferences`，`remember-workspace` 通过 `sharedSettings`。环境响应拥有 `remote: true` 来选择 HTTP 适配器，即使它的执行宿主是局部的。此旗帜目前指适配器传输，而非物理机器位置；呈现使用连接 `kind`。

`createWebLiveClient(workspace, connectionId?)` 将一个实例绑定在一个保存的连接 ID 上。native/Vite 代理的环境响应包括 `connectionId`；建造客户端时通过。`webRequest(request, connectionId?)` 在 `host/request` 中包装调用，因此改变选定的连接无法重定向一个旧的客户端的进行中操作。快照来源元数据载着 ID，所以导航写法使用相同的宿主。一个直接的托管浏览器使用其同源的服务端，可以省略 ID。切换前取消订阅旧客户端；已被接受的执行仍然属于他们的宿主。

`webRequest` 将 `manage`，`workspace` 和 `live` 传输到选定的连接。原生调用使用 Rust 传输；浏览器请求直接使用同源 Vite 代理或本地独立服务端，没有登录页面或访问令牌。

### 连接后 Workspace 选择

Start/connect 先发，再发 `{"operation":"workspace","action":"list"}`。使用带有绝对宿主路径的 `register` 来添加 Workspace；`open` 返回其规范路径和作用域，并附上其为 Web 客户端所接纳的 Mux。AppService 仅在相关 Session 职责归属结算后支持 `unregister`；未注册保存会话记录数据。GUI 连接目录不授予 Workspace 访问权限。选择一个 Workspace 不使用创建子进程宿主，也不拆分或取消另一个 Workspace 中接受的工作。

## 存储

现有 `models/`，模型 `auth/*-auth.json`，`coding/settings.json`，`data/`，`state/`，`lmux/` 保留其负责方。新建文件：

- `connections.json`：版本 1，`servers`，可选 `defaultConnection` 和 `lastWorkspace`；无内置凭据。工作区是导航偏好，连接条目的独立。
- `host.json`：可选的 `web` 监听器设置。
- `data/client-preferences.sqlite3`：原子 pin/unpin/visit 操作每穆克斯。
- `state/web/`：适配器发现，startup/owner 锁和服务日志。

显示首选项仍为 localStorage。开放窗口选择和草稿留在本地；持续最后访问的会话仅是一个恢复默认。这是一个单用户操作方配置，而不是新执行的账户系统。

## 监听器职责归属

`gui/web` 拥有 HTTP 解析，限制，原产地检查，静态资产，监听器启动，端点发现和生命周期。它是 Rust 代码和运行，没有桌面窗口。Web 监听器和 Tauri 共享 Rust 请求适配器并认证 AppServer 传输。现有的 AppHost/AppServer 契约仍然拥有会话和执行。此作用域仅覆盖本地 Web，并添加无账户或远程部署设计。

## Workspace 文件预览

管理的 GUI 将预览请求绑定在选中的 Session 的 Workspace 上，并激活连接。Tauri 和 Rust Web 通过共享的 Rust AppClient。AppClient 在发送 `workspace/request` 的 `preview` 动作前检查了认证的服务实例。AppService 使用其现有的 Workspace 端口和锁。Coding 目录检查 Workspace 仍在注册，其作用域指纹匹配。AppHost Workspace 注册表拥有原生目录和文件句柄。Coding 目录将它的边界结果投射到 AppServer 协议值中。

引用使用相对于 Workspace 的路径和可选的基数目录。Transcript 引用从 Workspace 根目录开始。Markdown 预览链接从显示的文件的父级开始。宿主读取在注册的根目录下方并拒绝链接并重放点数。结果仅限于 UTF-8 文本中的 128 KiB 或检查的第一个 128 目录条目。一个预览反映了读取时的文件系统。打开或关闭它不需要 Session 控制，Transcript 更新，Shell 命令或外部编辑器。

AppHost 的原生读取器属于管理的 Workspace 注册表。

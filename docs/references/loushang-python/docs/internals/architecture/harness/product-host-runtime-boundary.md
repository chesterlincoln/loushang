# 产品宿主的运行时边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-host-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/product-host-runtime-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.host.product_host` 拥有一个注入面向 Product 的宿主的可重用生命周期机制。它提供三个独立机制：

- `ProductHostAction` 和 `ProductHostAdapter` 用于启动、停止、输入、事件渲染、闲置等待、会话重新绑定、状态读写和处置；
- `ProductHostRuntime` 用于同步，面向行的输入，直到 EOF，停止或一个终端处理器故障；与
- `ProductHostTaskTracker` 用于排水 Product - 在有序宿主关闭期间启动的后台任务；
- `ProductHostStreams` 和 `dispose_product_host(...)` 为进程 stdio 绑定，并明确 Product 选择关闭回退。

这些机制没有定义客户端传输模式。`ChannelHost` 继续拥有标准 Channel JSONL 操作协议；Product 的旧版 RPC 或终端宿主可能使用下层的运行时而不成为 Channel 操作协议实现。

```text
stdin
  -> ProductHostRuntime
  -> Product adapter input handler
  -> Product session / work runtime

Product tasks
  -> ProductHostTaskTracker
  -> orderly host shutdown
```

## 产品绑定

一套 Product 用品：

- 输入解析和 output/error 表述；
- 状态读取器用于其本身的 Product 状态投影；
- 会话绑定、操作准入、prompt/model/tool 行为和取消策略；与
- 所有 Product 命令名称，参数校验和响应载荷。

运行时既未提供 Agent 会话协议，也未提供通用命令注册表。一个需要 Agent 控制的 Product 在此软件包之外绑定自己的 `SessionControlPort` 或等效。

## Current 接入

`ModeAction`，`ModeAdapter`，`ModeConfig`，`ModeState`和 `dispatch_mode_action` 是 Harness 宿主契约。Coding 保留了模式选择和 Product 装配，但没有兼容性定义。

Coding CLI 解决了通过 `ProductHostStreams` 注射或进程 stdio，并在通用关闭回退中使用 `dispose_product_host(runtime, session)`。它的 `--mode`，`--tui`，`--render-tool-events`和命令旗仍然是 Coding 语法：Channel 刻意供应没有通用的 CLI parser。

`ChannelHost` 为 Channel 消息封装 JSONL 输入使用 `ProductHostRuntime`。`harness.host.rpc.RpcHost` 对单独的 Product 命令传输使用相同的输入运行时和任务跟踪器。RPC 事件和诊断词汇仍然注入 Product 投影；命令路由，响应分帧，扩展 UI 关联和背景任务排水没有 Coding 兼容性负责方。

## 依赖规则

`harness.host.product_host` 可能只依赖于 Python 标准库及其同级模块 stdout 保护机制。它决不能是导入 Work，Channel，Agent，AI，Coding，Method 或 TUI 软件包。

运行时不得获取套接字，HTTP，WebSockets，认证，能力谈判，持久化订阅，replay/outbox 存储，会话创建，模型选择，UI 对话框或通用 RPC 命令模式。

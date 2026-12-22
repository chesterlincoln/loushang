# 产品宿主的运行时边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-host-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/product-host-runtime-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.host.product_host` 为通过注入接入、面向 Product 的宿主提供可复用的生命周期管理机制。以下机制可以独立使用。

- `ProductHostAction` 和 `ProductHostAdapter` 负责启动、停止、输入、事件渲染、等待空闲、重新绑定会话、读取状态和释放资源。
- `ProductHostRuntime` 按行异步读取输入，直到遇到 EOF、收到停止请求或处理器发生不可继续的错误。
- `ProductHostTaskTracker` 在宿主正常关闭期间等待 Product 启动的后台任务执行完毕。
- `ProductHostStreams` 和 `dispose_product_host(...)` 负责绑定进程标准流，并在关闭时执行 Product 显式选择的回退方案。

这些机制不定义客户端传输格式。`ChannelHost` 仍负责标准 Channel JSONL 操作协议。Product 的旧版 RPC 或终端宿主可以使用下层运行时，无须因此实现 Channel 操作协议。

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
- 用于读取自身 Product 状态投影的读取器。
- 会话绑定、操作准入、prompt/model/tool 行为和取消策略；
- 所有 Product 命令名称，参数校验和响应载荷。

运行时既未提供 Agent 会话协议，也未提供通用命令注册表。一个需要 Agent 控制的 Product 在此软件包之外绑定自己的 `SessionControlPort` 或等效。

## Current 接入

`ModeAction`，`ModeAdapter`，`ModeConfig`，`ModeState`和 `dispatch_mode_action` 是 Harness 宿主契约。Coding 保留了模式选择和 Product 装配，但没有兼容性定义。

Coding CLI 解决了通过 `ProductHostStreams` 注入或进程 stdio，并在通用关闭回退中使用 `dispose_product_host(runtime, session)`。它的 `--mode`，`--tui`，`--render-tool-events`和命令旗仍然是 Coding 语法：Channel 刻意供应没有通用的 CLI parser。

`ChannelHost` 为 Channel 消息封装 JSONL 输入使用 `ProductHostRuntime`。`harness.host.rpc.RpcHost` 对单独的 Product 命令传输使用相同的输入运行时和任务跟踪器。RPC 事件和诊断词汇仍然注入 Product 投影；命令路由，响应分帧，扩展 UI 关联和后台任务排水没有 Coding 兼容性负责方。

## 依赖规则

`harness.host.product_host` 可能只依赖于 Python 标准库及其同级模块 stdout 保护机制。它严禁导入 Work，Channel，Agent，AI，Coding，Method 或 TUI 软件包。

运行时不得获取套接字，HTTP，WebSockets，认证，能力谈判，持久化订阅，replay/outbox 存储，会话创建，模型选择，UI 对话框或通用 RPC 命令模式。

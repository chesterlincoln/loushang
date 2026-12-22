# 会话的远程调用操作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-rpc-operation-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-rpc-operation-boundary.md)（机器辅助翻译）

## Current 职责归属

| 职责范围 | 负责组件 | Product 职责 |
| --- | --- | --- |
| 严格的逐行 JSON 输入、解析失败处理及有明确终点的 stdin 生命周期 | `harness.host.jsonl_command_host` 和 `harness.host.rpc` | 提供 Product 运行时及选定的投影。 |
| 显式命令路由和未知命令回退 | `harness.host.rpc.routing` | 无。已接受的旧版命令由 Harness RPC 配置实现。 |
| 严格的响应与错误分帧 | `harness.host.rpc.output` 和 `harness.host.rpc.wire` | 通过类型化端口或兼容投影端口提供领域值。 |
| 管理后台提示词和 Bash 任务，并负责关闭时收尾 | `harness.host.product_host.ProductHostTaskTracker` 和 RPC 命令组 | Product 操作保留各自的执行语义。 |
| 提示词、输入、队列、生命周期、标识、重试和维护语义 | `harness.session.SessionOperationRuntime` | 绑定当前 Product 的会话控制端口和能力可用性。 |
| 标准 RPC 载荷语法 | `harness.session.SessionRpcOperationBinding` | 保留 Product 的预检结果和操作结果。 |
| Product 事件与诊断 JSON | 注入的 `RpcEventProjection` 与 `RpcDiagnosticsProjection` | Coding 提供投影功能和词汇。|

被接受的传输仍然是兼容性的旧版 Product RPC 词汇，但其实现负责方是 Harness。Coding 不保留请求 parser，响应投影器，模式外观接口或兼容性导入。

`harness.host` 不得导入 Channel，Work，Coding 或者一个 Product 软件包。`harness.session` 可能在必要时依赖于稳定的 Agent/AI 值契约，但并不依赖于 RPC 传输。

## 组件装配

```text
Product CLI composition
  -> RpcHost
     -> JsonlCommandHost
     -> JsonlCommandRouter
     -> Rpc command groups
        -> SessionRpcOperationBinding
        -> dynamically resolved SessionOperationRuntime
        -> current Product session
     -> Product event/diagnostic projections
```

操作获取器是故意动态的。Session 替换，还原，叉，克隆必须解决新的 Session 操作运行时，而不是保留在宿主构造中捕获到的控制端口。

命令团体是：

- `conversation`：提示词，方向，后续，中止，状态和提示词收尾；
- `session_lifecycle`：列名、create/restore/fork/clone、命名和重新约束；
- `model_settings`：模型，思考，队列，工具，重试和压缩设置；
- `transcript`: 会话记录查询与导出；
- `command_catalog`：命令库存，完成，并通过当前 Product Session 的允许命令调度器直接执行；
- `diagnostics`：诊断和错误 -- -- 报告查询；
- `packages`：软件包库存和生命周期；
- `bash_maintenance`：Bash 执行与维护控制。

每个组可能接受一个狭义的私有 Product 协议。它不得收到通用的全能力 Session 词典或增加第二个生命周期引擎。可选 Product 能力发现仅限于边界组的私有动态适配器；处理器依赖于语义的诊断信息，软件包和会话记录协议，而不是进行反射本身。宿主对会话事件订阅，扩展 UI 绑定和工具渲染上下文使用相同的模式。这些适配器解决了每个调用上的当前会话或者在生命周期重新绑定后重建，所以它们不会捕获一个过期 Session。

`execute_command` 只接受一个命令名称和字符串参数。它引用当前 Session 现有的 `execute_command_async` 端口并返回它的严格 JSON 结果；它不解释 Product 命令名称，不引用模型轮次，执行 Shell 命令或创建第二个命令注册表。缺少的命令和不可序列的结果是明确的 RPC 错误。

## 提示词与中止语义

`prompt` 只在 Product 预检成功后才确认。会话组拥有其后台任务，共享的 Product 宿主跟踪器在传输资源释放之前排水。`abort` 确认中止请求中的准入；提示词任务仍然为收尾负责方，并等待了整整一次闲置。

`SessionOperationRuntime.abort_turn()` 没有清除队列或中止一个活动命令。屏幕 TUI 构成这些额外的动作，作为用户的一个意图；远程和平原宿主可能选择不同的可见行为。

## Product RPC 和 Channel 是分开的

`harness.host.rpc` 参数和帧 Product 命令 JSONL。`channel.rpc_jsonl` 编码为1 `ChannelEnvelope` 帧，搭载 Work 操作，Work 事件或运行时事件视图。Channel 关联和取消不拥有 Product RPC 解析，命令路由或提示词任务收尾。

依赖方向为：

```text
Channel -> Work
Channel -> Harness
Harness -X-> Channel
Work ----X-> Channel
```

## 范围之外

此边界不为：

- 将 Product RPC 词汇替换为 Channel 操作帧；
- 将 JSON 定义为 Harness Session API；
- 将 Product model/provider 策略，Work 领域策略或 UI 呈现移动到 RPC 宿主；
- 引入 AppService，守护进程，回放或第二个事件总线；或
- 提取一个公用协议，仅仅因为命令表是大的。

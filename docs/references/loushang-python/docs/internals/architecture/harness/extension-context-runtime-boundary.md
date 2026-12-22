# 扩展运行时的上下文

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/extension-context-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/extension-context-runtime-boundary.md)（机器辅助翻译）

## Harness 的职责

Harness 负责：

- `ExtensionContext`、`ExtensionCommandContext` 和 `ReplacedSessionContext` 能力协议。
- `ExtensionUiContext` 提供跨平台的通知、状态、编辑器和对话框操作，操作名使用 snake_case。
- 与具体产品无关的扩展会话启动、关闭、刷新、切换、分叉、压缩和树事件记录，以及通用决策记录。
- 不透明的 `ExtensionRuntimeBindings` 能力记录，以及 Harness 现有的代次租约、绑定、刷新和失效机制。
- 未绑定时的安全默认行为，以及已绑定上下文过期时的失败处理。

契约中的模型、命令、会话记录和上下文值均不透明。Harness 不选择模型、不解析凭据、不解释 Product 的摘要类型、不管理 UI 渲染状态，也不调用 AI 提供商。

## Coding 适配器

Coding 导入常见的上下文契约和会话生命周期事件从 `loushang.harness.extensions.context`。旧版 `coding.extensions.types` 模块被删除；Coding 没有定义平行的上下文协议，生命周期记录家族或运行时绑定子类。

Coding 保留：

- Coding 消息、model/thinking 策略、标签和提供商注册的 `ExtensionAPI` 加法；
- 模型注册表和认证解析；
- Coding 命令描述符，代码工具语义，权限默认值和 Agent 工具调用结果适应；
- 压缩和分支 -- -- content/prompt 决策摘要；
- RPC、终端、HTML 和 TUI 呈现投影。

## UI 命名契约

扩展 UI API 只为 snake_case：

```python
context.ui.set_status("phase", "running")
context.ui.set_title("Review")
context.ui.set_editor_text("next task")
choice = await context.ui.select("Target", ["local", "remote"])
```

Pi 型别名如 `setStatus`，`setWidget`，`setTitle`，`setEditorText`，`getEditorText`，`onTerminalInput`，主题设置器，工作指标设置器，footer/header/component 设置器以及工具扩展设置器从协议，Harness bound/unbound 上下文，Coding RPC 包装器中移除。他们不是兼容性 APIs。

这不是变更的 JSONL 传输模式。通道可能继续排放 `method: "setStatus"` 等传输字段；那是传输投影，而不是一个 Python 扩展方法名称。

## 依赖方向

```text
Coding extension/session adapters
  -> harness.extensions.context
  -> harness.runtime binding leases
  -> Harness resources, tools, and channel ports
```

`harness.extensions.context` 不导入 Coding，一个 AI 提供商，Agent 运行时，Channel 实现或 UI 实现。产品通过 `ExtensionRuntimeBindings` 注入他们的能力，并在自己的边界上解释不透明值。

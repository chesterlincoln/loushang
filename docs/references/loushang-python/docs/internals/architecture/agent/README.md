# Loushang Agent 运行时

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/agent/README.md)

## 核心对象

- `Agent`：有状态的运行时外观
- `AgentState`：可变的运行时状态
- `AgentContext`：循环输入快照
- `AgentLoopConfig`：循环执行配置
- `AgentEvent`：生命周期和工具执行事件

## 与 Harness 的职责及依赖关系

`loushang.agent` 仍然是 `Agent`、Agent 基础构件及 Agent 循环的底层运行时包。

`loushang.harness` 负责各产品适配器共享的预备运行（prepared-run）契约：`AgentRunSpec`、`AgentRunResult` 和 `run_agent()`。这些构成唯一的预备运行契约，而不是再增加一层 `HarnessRunSpec`。

下一阶段的 Harness 目标比最初的外观层更广：`loushang.harness` 是产品无关的基础层，为 Coding 和未来产品线提供 Host、适配器、命令/效果、生命周期和诊断契约。它仍然不得负责具体产品语义、TUI 状态、方法规划、工作投影、提供商认证或默认模型持久化。

`loushang.harness` 依赖 `loushang.agent`；`loushang.agent` 不得依赖 `loushang.harness`。

原来的 `src/loushang/agent/harness` / `loushang.agent.harness` 兼容路径已被移除。代码应从 `loushang.harness` 导入。

参见 [ARD-001：Agent、Harness 和产品适配器边界](ARD-001-agent-harness-and-product-adapters.md)。
另见 [ARD-002：Harness 产品适配器基础层](ARD-002-harness-product-adapter-substrate.md)。
另见 [ARD-001：Agent 循环归属及扩展形式](../decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)——Agent 循环保留在 `loushang.agent`；其扩展形式为固定骨架加上注入的 `AgentLoopConfig` 端口，而非可替换插件。
详细的 Harness 重构规则见 [Loushang Harness 架构](../harness/README.md)。
当前模块职责清单见 [Harness 当前职责归属图](../harness/current-owner-map.md)。

## 事件流转

调用 `await agent.prompt(...)` 时，会按以下形式发出事件：

```text
agent_start
turn_start
message_start   (user)
message_end     (user)
message_start   (assistant)
message_update  (assistant deltas, zero or more)
message_end     (assistant)
tool_execution_start / update / end   (if tool calls exist)
turn_end
agent_end
```

当 assistant 消息包含工具调用时，工具执行完成之后才开始下一轮 assistant。`agent_end` 是本次运行的最后一个循环事件。

## 监听器契约

通过 `agent.subscribe(listener)` 注册监听器。

- 监听器仅在运行处于活跃状态期间被调用。
- 每个监听器接收当前活跃运行的中止信号。
- 按首次注册顺序等待各监听器执行。
- 重新订阅同一监听器不会创建重复的回调。
- `wait_for_idle()` 仅在所有被等待的监听器均已执行完毕后返回。

## AgentState 状态契约

`Agent.state` 暴露当前的可变运行时状态。

- `state.messages` 和 `state.tools` 返回当前内部列表的实际引用。
- 替换整个列表必须使用 `state.set_messages(...)` 和 `state.set_tools(...)`。
- `set_messages()` 和 `set_tools()` 复制列表本身（浅拷贝）。
- 对返回的列表执行原地修改，如 `append()` 和 `clear()`，会按设计修改当前 Agent 状态。

相关的状态字段：

- `system_prompt`
- `model`
- `thinking_level`
- `messages`
- `tools`
- `is_streaming`
- `streaming_message`
- `pending_tool_calls`
- `error_message`

## 生命周期方法

### `await agent.prompt(input, images=None)`

根据以下输入启动一次新的运行：

- 字符串提示词
- 单个 `AgentMessage`
- `AgentMessage` 列表

如果已经有其他活跃运行，则抛出异常。

### `await agent.continue_run()`

基于当前会话记录继续运行。

- 如果最后一条消息为 `user` 或 `toolResult`，循环正常继续。
- 如果最后一条消息为 `assistant`，则先执行队列中的引导消息。
- 如果没有排队的引导消息，则接着执行排队的后续消息。
- 如果最后一条消息为 `assistant` 且没有排队消息，则抛出异常。

### `agent.abort()`

如果存在活跃运行，则中止该运行。

### `await agent.wait_for_idle()`

等待以下条件全部满足：

- 活跃运行已结束
- `agent_end` 已发出
- 所有被等待的监听器已执行完毕

### `agent.reset()`

清除会话记录状态、运行时标志、挂起的工具调用、错误状态以及排队的引导消息和后续消息。

## 引导消息与后续消息队列

- `agent.steer(message)`：将消息加入队列，在当前 assistant 轮次结束后执行
- `agent.follow_up(message)`：将消息加入队列，在 Agent 原本即将停止时执行
- `steering_mode` / `follow_up_mode`：控制每次处理队列中的一条消息（`one-at-a-time`）还是全部消息（`all`）

当从以 assistant 消息结尾的会话记录继续运行时，引导消息优先于后续消息。

## 工具执行

工具执行由 `tool_execution` 控制：

- `parallel`：依次执行工具调用的预检，再并发执行可运行的调用；最终工具结果按照 assistant 中的原始顺序发出
- `sequential`：逐一执行工具调用
- 即使全局设置为 `tool_execution="parallel"`，单个工具的 `execution_mode="sequential"` 也会将整个批次的执行方式覆盖为串行
- 未指定 `execution_mode` 的运行时工具在 Agent/注册表边界被规范化为默认的 `parallel`

钩子：

- `before_tool_call(context, signal)`：在完成参数解析及校验后运行，可以阻止工具执行
- `after_tool_call(context, signal)`：在工具执行后运行，可以覆盖最终结果字段

工具生命周期事件：

- `tool_execution_start`
- `tool_execution_update`
- `tool_execution_end`

## 错误与中止语义

- 运行失败通过 assistant 失败消息呈现。
- 根据 assistant 错误消息更新 `state.error_message`。
- 已中止的运行呈现 `stop_reason="aborted"`。
- 已失败的运行呈现 `stop_reason="error"`。

## 代理流式输出

当模型流来自远程代理而非直接连接的提供商时，使用 `stream_proxy()`。

`stream_proxy()`：

- 根据代理事件重建标准 assistant 消息事件
- 在客户端重建尚未完成的 assistant 消息
- 将代理错误和中止映射为标准 assistant 错误事件

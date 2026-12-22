# ARD-001：Agent 循环的职责归属与扩展形式

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)

## 背景

一次跨 Harness 架构评估将 `loushang` 与 `deepseek-harness`（dsh，基于 Cordis 的插件式 Harness，主张“一切皆插件”）及 `codex-rs/core`（OpenAI Codex 的单产品 Rust 内核）进行了对比。

在对比中，`deepseek-harness` 将 Agent 循环本身视为可替换插件。这引出了进一步的问题：`loushang` 是否也应当将 Agent 循环移入 `loushang.harness`，并使循环本身可以替换？

当前代码已经给出明确的答案：

- 完整的轮次与工具执行驱动器位于 `loushang.agent/agent_loop.py`（`agent_loop`、`agent_loop_continue`、`run_agent_loop`）。
- 循环通过 `AgentLoopConfig` 配置，它暴露以下注入式行为端口：`transform_context`、`prepare_model_call`、`before_tool_call`、`after_tool_call`、`stream_fn`、`get_mailbox_messages`、`get_steering_messages`、`get_follow_up_messages` 及 `tool_execution`。
- [ARD-001：Agent、Harness 和产品适配器的职责边界](../agent/ARD-001-agent-harness-and-product-adapters.md) 已经确定依赖方向为 `loushang.agent -> loushang.ai` 和 `loushang.harness -> loushang.agent`，禁止 `agent` 依赖 `harness`。

如果没有记录这一决策，未来的架构评估可能将这一职责归属误读为缺陷，并提出将循环移到 Harness 中或将其变成可替换插件的建议。本 ARD 旨在防止这种判断错误反复出现。

## 设计决策

### 1. `loushang.agent` 负责 Agent 循环；Harness 不负责

Agent 循环是 `agent` 层的能力，而非 Harness 能力。
`loushang.harness` 是跨产品的产品适配器基础层，负责准备并运行产品工作；它按设计依赖 `loushang.agent`。这种分层是有意为之：

```text
product adapters
  -> loushang.harness
  -> loushang.agent
  -> loushang.ai

loushang.harness -> loushang.agent   # allowed, required
loushang.agent -> loushang.harness   # forbidden
```

将循环移入 `loushang.harness` 会反转这一依赖关系，并重新引入 ARD-001 和 ARD-002 所消除的耦合。循环保留在 `loushang.agent`。

### 2. 扩展形式为“固定骨架 + 注入端口”

循环是稳定的骨架。产品及 Harness 特有的行为通过 `AgentLoopConfig` 注入端口提供，而不是替换循环。已接受的扩展接口如下：

- `transform_context` —— 在转换为提供商消息之前调整上下文。
- `convert_to_llm` —— 将 Agent 消息映射为提供商的消息形式。
- `prepare_model_call` —— 解析单次调用选项及持久化提交状态。
- `stream_fn` —— 替换模型输出流（如代理流式输出）。
- `before_tool_call` / `after_tool_call` —— 拦截工具生命周期。
- `get_mailbox_messages` / `get_steering_messages` / `get_follow_up_messages` —— 在每次模型采样的边界提供排队输入。
- `tool_execution` —— 选择并行或串行工具调度。

这些端口就是插件边界。它们使循环保持产品无关，由产品适配器负责策略、载荷语义和提供商行为。

### 3. 循环本身不是可替换插件

`loushang` 不接受将循环本身作为可替换插件的方案（正如 `deepseek-harness` 对其 `agent-loop` 服务的处理方式）：

- `loushang` 围绕稳定的基础循环分层，而非围绕“一切皆插件”的运行时分层。
- 可替换循环会在没有得到证实的需求的情况下扩大扩展接口：现有端口已涵盖模型传输、上下文调整、工具拦截、输入队列及调度模式。
- 替换整个循环还会将其中止、顺序及工具调度不变量交由其他职责方保证，从而削弱固定骨架提供的保障。

如果未来的需求确实需要在循环内进行多消费者拦截，正确的第一步是在 **`loushang.agent` 内部** 扩展现有端口或增加可组合的事件接口，而不是迁移或替换循环。

## 影响与取舍

### 收益

- ARD-001 和 ARD-002 所确定的 `agent -> harness -> product adapter` 依赖方向保持不变，并被记录为明确且支撑整体架构的设计决策。
- 未来的架构评估有稳定的参考依据，不会再次推导出“循环归属 Harness 之外是一种缺陷”的结论。
- 循环保留其中止、顺序及调度不变量的职责。
- 扩展接口依然较小且易于测试。

### 代价

- 跨 Harness 比较可能仍会在“一切皆插件”的评价标准下为 `loushang` 打更低的分。这种差异是有意的设计选择，而非缺失：两个 Harness 的优化目标不同。
- 无法通过现有端口表达的产品行为，需要显式修改 `loushang.agent`，而不是在局部替换插件。

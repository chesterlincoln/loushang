# 09 Agent 执行循环

一次 Agent 运行可以包含多个模型回合。模型在某一回合提出工具调用后，Agent 等待这一批调用产生结果，再把结果交给下一回合。界面看到助手文字停止增长时，工具可能才刚开始执行。

## 事件顺序

运行从 `agent_start` 开始，以 `agent_end` 结束。每个回合由 `turn_start` 和 `turn_end` 包围。消息在开始与结束之间可以有零次或多次更新。工具执行发出开始与结束事件，期间可报告进度。

举例来说，模型先要求读取两个文件，随后根据文件内容回答用户。第一次助手消息结束后会出现两组工具事件，第二次助手消息才给出最终回答。Agent 按注册顺序调用监听器，并等待每个回调完成。所有回调结束后，等待 Agent 空闲的调用才会返回。

## 工具执行顺序

1. 解析并校验参数，依次进行执行前检查。检查可以阻止某次调用。
2. 并行模式下，通过检查的调用可以并发运行。任一工具显式要求串行时，整批改为串行。
3. 执行后的钩子可以调整返回字段。即使第二个文件先读完，最终结果仍按模型原始调用顺序交付。

## 在运行中改变方向

- **引导消息**在当前助手回合结束后参与处理。
- **后续消息**等到 Agent 原本准备停止时再处理。

从以助手消息结尾的记录继续执行时，先检查引导消息，再检查后续消息。两队列都为空时，`continue_run` 报错。运行中再次调用 `prompt` 会被拒绝。两类队列各自可以设置逐条或整批消费。

运行失败和主动中止分别保留 `error` 与 `aborted` 原因。中止不会撤销已经产生的外部影响。

## 扩展范围

Python 版由 Agent 持有唯一的执行循环。Harness 通过预备运行接口调用它，产品可以注入上下文转换、模型调用准备和工具钩子。将整个循环换成插件会改变事件、排队与取消的保证，第一版沿用现有决策。

**设计依据**　[Agent](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/README.md) · [职责边界](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/ARD-001-agent-harness-and-product-adapters.md) · [循环决策](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)

---

[← AI 模型接入](08_ai.md)　·　[目录](00_index.md)　·　[Harness 执行管理 →](10_harness.md)

# 16 会话与回合执行

用户在 Agent 运行测试期间补充“先别改文件，只解释失败原因”。系统需要明确这条消息是要改变当前方向，还是等 Agent 准备结束本次运行时再处理。客户端应让用户知道消息是否已排队、Agent 何时会处理。

## 消息怎样进入会话

产品把界面、SDK、RPC 或扩展的输入转换为应用消息。启用应用消息运行机制时，Harness 按指定模式投递。

| 模式 | 适用意图 | 处理时点 |
| --- | --- | --- |
| `direct` | 直接记录一条消息 | 提交成功后更新上下文和界面，不主动发起模型回合 |
| `trigger_turn` | 发起一次交互 | 交给回合执行接口 |
| `next_turn` | 为下一轮补充材料 | 追加到下一轮队列 |
| `steering` | 调整当前运行的方向 | 在当前助手回合结束后处理 |
| `follow_up` | 本次运行结束前追加任务 | Agent 原本准备停止时处理 |

上例适合使用 `steering`。引导消息可以改变后续步骤，但无法保证已经启动的命令立即停止。需要中断时，调用方应使用指向具体执行的控制操作。

## 受理与记录

直接记录消息时，`TranscriptCommitter` 先提交并返回持久化回执，产品随后刷新上下文、投影消息开始和结束事件。其他模式经 Agent 事件路由进入同一提交组件。队列和客户端都不另写消息正文。

应用消息标识用于关联投递，持久化记录标识用于查找已经提交的内容。同一 `application_message_id` 不能绑定两份不同正文。相同消息重复提交时记录可以去重，但反复排队或触发回合仍可能执行多次。客户端切换会话后，仍应按原目标处理回执，避免将旧会话的输入显示在新会话内。

**设计依据**　[会话接口](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-facade-boundary.md) · [生命周期](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-lifecycle-runtime-boundary.md) · [模型调用](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-model-call-closure-boundary.md) · [输入投递](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/application-input-runtime-boundary.md) · [Agent 队列](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/README.md) · [回合协调](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/host-turn-session-orchestration-core.md)

---

[← Ontology 本体与语义事实](15_ontology.md)　·　[目录](00_index.md)　·　[工具执行、审批与沙箱 →](17_tools_and_policy.md)

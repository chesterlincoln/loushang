# 32 事件、追踪与诊断

用户看到两次相同回复时，可能是模型真的被调用了两次，也可能是同一条记录被界面重复展示。排查时需要把模型调用、运行事件、会话提交和工作记录区分开。

| 记录 | 能证明什么 | 不能单独证明什么 |
| --- | --- | --- |
| AI 调用追踪 | 选择了哪条模型通道、请求和响应处于哪个阶段 | 用户已经看到完整消息 |
| Agent 和 Harness 事件 | 回合、工具和执行控制的先后关系 | 工作已经验收 |
| Transcript 提交回执 | 指定记录已写入会话存储 | 所有监听器都已处理完毕 |
| Work 日志 | 某项工作的事实、结果和终态 | 旧结果足以证明新增要求已满足 |

## 消息写入与展示的先后关系

存储追加成功后，提交组件取得回执，发布 `transcript.record_committed`，随后其他运行事件才能引用这条已提交的记录。追加失败不发布提交事件。追加成功后即使展示失败，也不能通过重复追加修复界面。

`AgentSession.subscribe_runtime_events()` 提供原始运行事件流，旧接口 `AgentSession.subscribe()` 提供的视图会隐藏 `transcript.record_committed`。旧订阅未收到通知不能证明写入失败。

查重时先比对会话与记录标识，再检查对应的模型调用和工具调用标识。若只找到一条已提交的记录，优先检查事件订阅与界面重放。若确有两条记录，再核对投递和重试路径。

## 诊断信息如何导出

Harness 提供通用的阶段、来源、级别和关联字段。产品决定收集场景和导出材料，写入器只接收明确的输出位置及已经转换好的内容。压缩包内的文件名不能使用绝对路径或包含上级目录跳转（`..`）。默认脱敏仍须生效，序列化失败时不能退回到任意对象的完整字符串。

**设计依据**　[依赖](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-dependency-direction.md) · [投影](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-projection-channel-boundary.md) · [诊断](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/diagnostics-core-boundary.md) · [模型追踪](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ai/loushang-ai-trace-events.md) · [会话事件](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-runtime-events-boundary.md) · [诊断导出](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/diagnostics-export-boundary.md)

---

[← 命令、RPC 与 Channel](31_commands_channel.md)　·　[目录](00_index.md)　·　[CLI、TUI 与 GUI 交互 →](33_clients.md)

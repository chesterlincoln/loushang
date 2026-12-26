# P03.1a · 原地查看会话

[外部设计](../../proposals/session-inspection.md) · [会话现状](README.md) · [范围 S04、S18、S21](../system/upstream-scopes.md)

核对 zhnt/loushang 的 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。依据 docs/internals/architecture/harness 下的公开设计。未读上游代码、测试或示例。

- conversation-persistence-refactor.md 的 ConversationStore 以持久记录数表示修订号。读取不静默修复。提交答复丢失时先按操作身份核实。索引和选择器不证明已提交。该文描述目标契约，不断言所有适配器都已实现。
- session-discovery-continuity.md 要求对目标历史重新核实来源和修订，不默认加载附件。agent-transcript-file-store-boundary.md 区分底层记录与上层会话语义。这里先交付已知完整绑定的可信读取。目录发现、同名冲突、显示脱敏和跨工作区选择由后续消费者单独验证。

Rust 134aa6a80 的 Session::open 在不存在时创建文件，活跃写者持锁时返回 Busy，取得锁后还可能追加 Interrupt。用它实现查看会改变用户的任务。since 只服务现有写者。要保留旧版重启的保守语义，另给宿主只读入口。P03.1a 证明在途和离线记录可核对，覆盖 J04–10 的底层前提，不关闭任一完整旅程。

后续 P03.1b 验证目录、锁名或日志被替换时原写者停止提交。P03.1c 依照[续接规则](../../design/03-continuation.md)替换仅凭 Resolve.note 解除未决的旧行为。保留提交事实与执行凭证的区别。列表、命名、分支、导出、清理、队列、上下文和跨端授权都不能从本节点推断通过。

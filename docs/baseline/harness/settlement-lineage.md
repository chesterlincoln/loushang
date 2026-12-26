# HR11 · 同一分支上的执行和确认

[执行方职责](settlement.md) · [分支](../../design/harness/12-branches.md) · [核对范围](../../proposals/settlement-lineage.md)

复核 zhnt/loushang lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 公共协议，见 docs/internals/architecture 下的 decisions/accepted/ARD-022-command-execution-lifetime.md 和 harness/session-model-call-closure-boundary.md 第 247、278 行附近。执行方负责收尾，未知提交按原操作重读。没有要求 Rust 必须沿用特定存储格式。分支原件的确认范围属于 Rust 自主设计。未引用 Python 测试或示例。

Rust 1ff383731 在 [settlement.rs](../../../src/harness/session/settlement.rs) 保存原目录、标记、决定、调用及当时的本地历史。分支的本地序号独立。现有 storage::checksum 的参数中没有祖先。两份独立分支可具有相同本地记录而继承不同历史。目录检查仍独立有效，仅能从这里推断历史判断少一项信息。不同目录之间应始终拒绝，不能由历史相同推断跨目录确认成功。

[HR10](../../reviews/harness/note-target.md) 对备注限制了根会话。不能把这一限制搬到执行方。新分支可以独立批准并产生自己的实际执行，正常重开必须能按原批准收尾。目标是增强已批准前缀所覆盖的身份，同时保留重试与正常续写。HR04 的公开查询和观测、APP-02 的主体控制与会话对账仍各有验收条件。

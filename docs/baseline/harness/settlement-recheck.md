# HR04 · 重查中断执行时如何认准原意图

[候选契约](../../proposals/settlement-recheck.md) · [原执行方确认](../../design/harness/06-settlement.md) · [评审与复现](../../reviews/harness/settlement-recheck.md)

目标是让笔记产品的受信宿主在 A 已核实、B 仍待核实时处理迟到的 A 消息。旧消息不能占用 B 的备注，更不能触发再次采样、执行或交付。覆盖 P03.1c 与 [任务 B、C](../../acceptance/product.md) 的一段，关联 F02、H-02、SYS.2 和 APP-02。H-01 是 H-02 正式验收前置。这里只核对独立 SDK 中既有审批位置，不借用待审的输入、启动或清理契约。

## 上游依据

核对 zhnt/loushang 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，相关公开文档未改动。仅用 docs/internals 下原文。strategy/strategy.md 第 17 行与 glossary/loushang-product.md 第 32 行要求可恢复的工作和产品中立机制。architecture/architecture-overview.md 第 22–26 行和 architecture/subsystem.md 第 137–139 行分别约束 Agent、Harness、Hosting 与 AppHost 职责。以下路径相对 architecture。

- decisions/accepted/ARD-004-resume-history-and-current-authority.md 第 86–99 行区分只读核实与当前准入。历史回执没有现行执行权。
- decisions/accepted/ARD-022-command-execution-lifetime.md 第 13–17、48–61、73、82 行把唯一执行事实与界面通知分离。原执行者负责确认和清理，失联或停止等待不足以认定结束。
- harness/conversation-persistence-refactor.md 第 355–384 行给出修订、重复操作与冲突设计。harness/session-model-call-closure-boundary.md 第 278–279 行要求用原操作身份重读。后者直接约束模型输入，本提案仅借鉴该恢复原则。未验证 Python 实现或数据互通。上游资料没有规定本提案的 Rust 类型和备注位置编码。

## 现有能力和反例

Rust `34efe71253f0e1d44aa120f5d82b04439884224e` 的 [原执行凭据](../../../src/harness/session/settlement.rs)绑定原目录和标记、会话绑定、历史前缀、决定序号及调用。发布 Settled 与操作 ID 共用一条记录。[会话](../../../src/harness/session.rs) 第 152–180、273–304 行拒绝直接写 Resolve 或 Settled，重放返回原位置且不发执行许可。只有一个未决时，Note 仍依赖当前状态。[服务](../../../src/apphost/service.rs) 第 350–368 行还会给每次备注新建操作 ID，且没有在线执行者结案接口。

按历史 old_resolution 的同写者顺序运行临时 legacy.rs。A 的原确认重放返回位置 6，fresh 和执行权均为假。旧式 Resolve 返回 Denied，B 仍是 Unresolved。迟到的 A 备注却占了 B 的位置 12，B 本人的备注得到 State。反例发生在低层受信入口。历史报告中的“两次说明让 B 回到 Idle”未在本版本重现，不据此推断当前四端能连续发出该序列。

[重开](../../design/harness/09-resume.md)可在接管前读原日志，[分支](../../design/harness/12-branches.md)使用独立会话 ID。手工拼接这些能力仍需宿主每次复核权限、定位原意图、检查完整处置，避免把观察者取得的操作号当授权。新提案集中这些核对。真正的执行端身份、丢失原凭据后的未提交事实、宿主持久保存请求和跨端接管仍待验证。

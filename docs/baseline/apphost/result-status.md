# AP05 · 封账后还能确认这份交付吗

[服务与会话](../../design/apphost/01-service.md) · [续接与证据归属](../../design/03-continuation.md) · [设计候选](../../proposals/result-status.md)

## B1　上游的三个不同问题

核对指定的 `lane/gui` 工作树，提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。只查现行设计与公开协议声明。以下路径相对该版本。

- `docs/internals/strategy/strategy.md`、`glossary/loushang-product.md` 的 AppHost 条目及 `architecture/{architecture-overview,subsystem}.md` 将可验证交付列为产品目标，区分装配、履约与产品语义。后三处路径相对 `docs/internals/`。同处 `architecture/apphost/contract-model-a0.md` 的 A0.4 与 `src/loushang/appserver/ports.py` 的 AppServerProductPortsV1 分开会话、投影和可选工作端口。关停的各阶段证明也不能互换。
- `src/loushang/appserver/execution/operation.py` 的 ExecutionStatusV1 有成功、失败和中断三种执行终态。`src/loushang/appserver/method_work.py` 的 MethodWorkQueryV1 单列 handle、execution 和 observation，工作观察区分有记录、尚未观察到、未提交和未知。一项执行结束，不足以回答工作是否成功。
- `docs/internals/architecture/harnesswork/README.md` 分开履约记录、回放和领域规则，持久类型化结果仍有条件。该目录下的 `key-designs/evidence-handoff.md` 自标为草案，EH-01、03、04、07 对绑定、可读性和达标的区分可作对照，不能据此断言整个上游已具备交付查询。本节点未验证 Python 运行情况，不采用其存储格式。

## B2　一次已完成的分析可能已失去交付依据

Rust 基点 `70b12e3cb57fa919516ebfe2c26df994b7da5f51`。[服务视图](../../../src/apphost/mod.rs)的 Phase 表示会话运行阶段，[工作投影](../../../src/harness/work.rs)的 Stage 只有 Open、Changed、Verified、Stale。二者没有携带某项独立履约的封账回执或当前产品确认。用户在另一个会话继续问答也不能改变历史检查结果。不能用 Idle、中文状态或最近一次模型输出计算交付。

[尝试](../../design/harnesswork/03-attempts.md)和[终局](../../design/harnesswork/04-lifecycle.md)另有可直接使用的公开入口。View::replay 在原截点给出最后一次尝试和控制阶段。Ledger::inspect 在同一账本末尾重新核对报告，并在最新结果是产出或检查时对照当前产物。即使历史为 Completed，后来换代也会返回 Outdated。取消后迟到的通过同样不能覆盖 Cancelled。两项接口都没有替产品签收。

本节点在 P07、SYS.3 与 APP-04 之间验证一项读操作。受信产品已经受理一项双步骤工作，操作者核对最近尝试是否收尾、整项工作是否完成、材料今天能否核实，以及原产品当前是否确认相同版本。用历史封账直接显示为当前交付是待证伪的消费规则，不声称既有服务已经这样做。当前会话可以并列查看，不能拿会话游标、工作内序号或同名工作跨库拼接。会话实时观察、真实 Coding 产物绑定、取消驱动、托管和四端均有各自前置，不依赖其未通过候选。

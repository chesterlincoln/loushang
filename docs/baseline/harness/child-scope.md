# HA04 · 子任务继承权限和收尾

[治理设计](../../design/harness/02-governance.md) · [子任务提案](../../proposals/child-scope.md) · [产品范围](../../PRODUCT.md)

本项对应 P03.2、H-03。父任务准许一次协作，子任务只能在交集内操作。批准到启动之间仍可能撤权。已经启动的子任务必须有人负责收尾，清理失联时禁止借重开再执行。首个可独立验证的问题是单个受信宿主内，谁在交付时检查两个上限、谁保留清理责任、谁决定能否接续。

## lane/gui 的依据

核对 zhnt/loushang 的 lane/gui 工作树，提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，所引路径与提交相同。以下均相对 `docs/internals/`。只核对设计和公开协议，未运行上游产品或查阅上游实现、测试和示例。

| 位置 | 已有约束与取舍 |
| --- | --- |
| strategy/strategy.md 第 1–18 行、glossary/loushang-product.md 第 32–34 行、architecture/architecture-overview.md 第 20–25、71–72 行、architecture/subsystem.md 第 64–73 行 | 产品提供领域策略，Harness 管理技术协作与生命周期。模型与工具循环仍归 Agent，子任务无权凭自己的文字提高权限。 |
| architecture/harness/multiagent/technical-runtime-and-tools.md 第 1–24、300–315 行 | 文档将协作边界标为已实现。角色指定可用工具、权限与派生限制，模型不控制无上限授权。采用角色约束，暂不导入完整调度器。 |
| 同目录 child-session-composition.md 第 39–55 行、run-handle-boundary.md 第 259–265 行 | 先封闭新输入，等待在途工作，由原责任者收尾。清理失败不发布关闭，不提前释放容量。仅重试未完成的清理，不能重做任务。 |
| 同目录 limits-and-projection-boundary.md 第 32–35、81–94 行 | 工作返回和资源关闭是两件事。子任务完成不等于整个实体已关闭。单次原型只计本次资源，不推导树容量。 |

上游资料未给出此 Rust 工具在提交意图与实际调用之间的同步协议，也未证明能跨进程找回清理者。这里将 H-03 的撤权时点作为独立要求，不承诺 Python 协议、配置或历史数据兼容。

## Rust 差距

核对 Rust `54064c4df09def24697029e1dac5926428cf5e02`。可依赖的公开形状见 [Session](../../design/harness/01-session.md)、[原执行方确认](../../design/harness/06-settlement.md) 和该提交的 `src/harness/governance.rs`。重审状态另计，工作树中同时进行的治理改动未作为前置。

- Session 保存意图、结果和未决事实。Run 校验提案和版本，写下决定，通知交互层后才调用受信 Product。父任务的在线授权不在这些参数里。旧接口允许产品主动复核，缺少共同的父子授权和收尾契约。
- 反例在独立消费工程用本地计数器提交一次调用。模拟父授权在正向 Decide 通知中失效。旧消费方只复核版本和取消，实际计数为 1，要求为 0。该反例证明只靠批准和版本不足，不表示 SDK 忽略了已传入的父策略。
- 公开 Run 的 perform 未移交可供重开核实的 Execution。只凭清理完成不能向日志补写 Settled。先验证未决保持冻结，后续须把原意图与实际执行端及清理凭证可靠关联。不能为解除冻结修改会话规则。

AG-01、H-02、W-04 仍是 H-03 汇合前置。另须验证多子树、撤销传播、真实工作区及命令回收、并发冲突、切端和崩溃恢复。原型不授权插件、不打开外部进程、不声称已完成这些工作。

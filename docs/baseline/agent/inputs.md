# AG02 · 连续交互与输入归属

[旧对象与差距](r2-loop.md) · [输入契约](../../proposals/agent-inputs.md)。核对 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，以下相对 docs/internals/architecture。仅查阅设计和公开协议。

- decisions/ARD-001 固定循环并注入 mailbox、steering、follow-up。agent/README.md 的 continue_run 和队列约定区分带待处理输入的历史和以助手文本结束的历史。补充先于后续，允许一次一项或全部。上游在无可继续输入时报告调用错误。Rust 将显式查询已结束回复后的空队列视作正常空闲，返回 Complete 且 turns 为零，避免无意义重采样。
- harness/application-input-runtime-boundary.md 明确直接提交、触发新轮、下一轮、补充与后续的协调和持久提交责任。排队、提交、执行分别有不同失败边界。harness/multiagent/technical-runtime-and-tools.md 规定系统通知在安全采样边界交付，无权自动唤醒空闲父会话或混入可编辑预览。
- Rust 1b12c77e5 的 prepare 可提供已提交历史，但调用者无法在同一个预算内继续完整回复之后的工作。额外循环会重置工具余量及重复检查。J24 要求运行中补充和随后执行，J26 要求子会话的通知隔离。AG02 只负责安全交付顺序和同一运行的预算。P03 接入真实队列、身份、持久化、异常核实和通知清理，P07、P08 再验证运行中输入的界面、控制权与回执。

# AG06 · 逐项核对同一批工具的执行结果

[契约](../../proposals/agent-tool-batch.md) · [唯一循环](../../design/agent/01-loop.md) · [SDK](../../design/agent/05-package.md) · [回填限额](../../design/ai/29-roundtrip.md) · [本地会话](../../design/harness/22-call-identity.md)

上游 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md 第 43–76 行确定单一循环和执行端口。agent/loushang-agent-types.md 第 79–96 行允许串行与并行。这里仅审 Rust 已有的串行语义。并行的顺序、撤销和部分确认仍须另行设计，不可由线程数推断支持。不参考 Python 测试、示例或实现。

在 1ad127e76 上，tests/agent.rs 已覆盖取消、未知、拒绝和批内重复，tests/agent_boundaries.rs 覆盖取消和提交冲突。整改 AG-02 要求把成功第一项、未知第二项、未交付第三项及下一次的真实发送数放在同一宿主中核对。F10b 中本地键不同的两条回执均不授予执行权。由 Agent 校验本次可见历史与整批预算，宿主保管不可见历史的权威记录。HR01 另有真实持久化回归。不能从低层日志可构造一个状态推导实际会再次执行。

# HR06 · 会话状态变更的职责复查

[Q4](../../reviews/system/static-quality.md) · [会话契约](../../design/harness/01-session.md) · [验证提案](../../proposals/transition-quality.md)

lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/decisions/accepted 中，ARD-004 将历史与现行权限分开，ARD-005 规定输入与绑定共同提交，ARD-007 要求在原记录中核实效果。三者均有未完成的实现部分。公开规范不决定 Rust 如何拆分状态转换，未读 Python 实现、测试或示例。

Q4 早期记录定位 append。5b97f85e7 的 src/harness/session.rs 中，原有动作和重放已归入 transition，仍由该函数 L163–342 一并执行原写者复核、去重、容量、状态分派、审批时钟、队列、保存和发布。已有恢复和单写者不变量必须优先保留。当前版本还要区分在线提交与旧事件重演的调用身份规则。

本次在独立 SDK 的定向取证中，原函数 CC 为 44，行覆盖 99.2424%，CRAP 为 44.0008。最初未包含 sampling，sampling_head 的零覆盖不适合推断全部现有测试，补测三个直接消费者并使用同一批配置复算。复杂度和覆盖率都不能替代故障断言。目标仅为固定已提交行为、验证一组等价拆分，尚未合并 HR02、新的执行准入或其他待审协议。

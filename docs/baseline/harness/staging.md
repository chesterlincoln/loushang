# HR12 · 重启时能否区分已经取走的补充

[受理现状](queue.md) · [取件候选](../../proposals/staging.md) · [Agent 的消费承诺](../../design/agent/03-inputs.md)

在 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ 下复核 harness/application-input-runtime-boundary.md 第 5–23 行和 agent/README.md 第 130–136 行。编排者管理队列，正式消息只有一个提交方。先处理当前任务补充，再处理后续。应用消息身份与持久化位置不能混用。没有从这些条款推导跨进程取件保证。这里只取公开设计，持久取件是针对 R2 P02、P03 和真实重启的 Rust 设计。

在 5ae36e8cb 的 [受理接口](../../../src/harness/session/inputs.rs) 排入 99 和 10，首项仅由宿主选到内存。完整工具观察之后断开，重新选择并接管。两个原件均留存，却查不到取走 99 的操作。旧版只承诺受理和撤回，符合原约定。真实风险是后续消费者把两项都当成从未取过，或为了避重而伪造用户撤回。与 [AG08](../../proposals/agent-continuous-delivery.md) 的内存交付在同一临界区提交历史不同，实际队列文件和上下文没有共享事务。先验证怎样保留取件事实，再验证上下文提交。任何一步都不能自行授予再次发送的权限。

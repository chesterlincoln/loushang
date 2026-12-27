# HR22 · 写接管前的身份分配

[前序模型结果](model-outcome.md) · [本节点设计](../../proposals/write-identity.md)

2026 年 12 月 27 日核对 zhnt/loushang 的 lane/gui 工作树位于 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，docs/internals 无本地修改。下列位置相对 docs/internals/architecture，只读设计，不推断实际发布状态。

- decisions/accepted/ARD-005-resume-continuation-commit.md 第 89–132 行把原始输入绑定、消息提交、对外效果、运行发布和模型尝试分开。证据不全时保持未知，重新准入要核实现行代次。


在 HR21 实现核查期间，另按 388ae6ddf 的未变会话文件复核写接管。hr22_writable 的调研见 R2/HR22-study/writable.md。上游同版 harness/session-discovery-continuity.md 第 43–70、89–107 行涉及来源选择、身份校验和删除次序，未规定 Rust 如何报告系统随机源失败。以下是 Rust 版的工程问题。

在 Linux 默认依赖配置下，uuid 1.30.0 的 src/v4.rs 第 33–38 行调用随机源，src/rng.rs 第 58–66 行在获取失败时可能 panic。受信宿主即使只打算接管未结束的工作，重新打开也可能先写入中断。现有四处操作没有将该类分配失败传回调用者。

| 产生身份的位置 | 必须核实的后果 |
| --- | --- |
| [会话中断](../../../src/harness/session.rs)第 150–167 行 | 接管失败保留原状态、释放未交出的写权。重新核实后只追加一次中断，已执行但未确认的效果仍待核实 |
| [队列创建](../../../src/harness/session/inputs/journal.rs)第 122–134 行 | 没有新身份就不发布队列。不能将损坏或未知的已有队列当成空队列 |
| [输入收录](../../../src/harness/session/inputs/commit.rs)第 36–66 行 | 身份生成失败时没有新的本地收录，既有入队依据仍能查询，不能据此补发 |
| [会话退休](../../../src/harness/storage/discovery/retirement.rs)第 152–179 行 | 生成事务身份失败不得新增退休回执或清理原件，预先存在的回执仍按原操作核实 |

## 隔离实测

基于 67cacd0bb 的会话源码，Linux x86_64。见 R2/HR22-D1 的 seed.sh、seed.rs 与 seed.log、seed.err。仅在一次性依赖副本中模拟系统随机源不可用，保留依赖原错误处理。对正在运行的记录执行 Session::open 触发 panic，独立读取仍为第 1 条 Running。没有改系统或全局缓存，未在真实故障机器上测试。

另在原型中固定新中断与上次中断同号。second.log 显示 recover 返回成功，原型检查期望冲突而失败。原有重放按操作号和动作相同返回旧回执。对调用者显式重放这是合理行为，对内部新发的中断却不能表示本轮已中断。需要同时验明追加结果和实际状态。

# H02b · 写者离开时解除占用

[协议](../../proposals/session-release.md) · [评审](../../reviews/harness/release.md) · [H02](writer.md)

zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/harness/agent-transcript-lifecycle-boundary.md 要求生命周期与所有者负责释放，conversation-persistence-refactor.md 要求按同一排他边界核对并提交。未找到 Linux 子进程继承锁的具体上游承诺。本节点处理 Rust 存储自身的实现风险，不涉及 Python 源码、测试或示例。

Rust 4a40c128b 的 H08 已把派生进程试验与立即接管分开。后续 HIN01-I2 工作区并行运行中，确认失联后立即重开和接管写入中断后立即重开两项又一次报 Busy。隔离重试可通过，未捕获当时内核句柄，不判定唯一原因。已用两个独立反例验证一种实际窗口。H08 的 fork 实验中子进程尚未 exec，父进程关闭自己的文件后其他打开仍无法上锁。在 H02b 中用 try_clone 保持同一个打开文件描述的副本，复现持有者已释放但 H06 接管仍 Busy。

旧写者若未主动解锁，关闭一个文件描述符不一定释放锁。HOST02 已对工作区对象显式解锁。会话文件和目录的获取路径、错误处理和所有权不同，不直接套用其类型。H02、H06、H08、H09 及 HIN01 都需要核实释放边界。

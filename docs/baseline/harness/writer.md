# P03.1b · 失效的会话写者

[契约](../../proposals/session-writer.md) · [会话原设计](../../design/harness/01-session.md) · [只读核对](inspection.md)

核对 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/harness/conversation-persistence-refactor.md 的 FileConversationStore 负责文件锁、比较修订、提交和同步。原地变更语义会使相同记录数失去区分力。agent-transcript-file-store-boundary.md 将存储锁与会话生命周期分别交给适配层和宿主。此处引用的是职责和设计约束，未查阅上游实现、测试和示例。

Rust 224662b23。launcher 选定本地目录与完整 Binding，Session::open 持有打开的目录和锁句柄。旧实现对提交目标没有持续核实。用只含会话模块的独立工程，分别在两次调用之间改变一项，三个反例全部复现，证据为 H02-R2-D1 的 before.rs 与 red.log。

- 锁文件被改名，另一写者可从原路径打开并提交新记录。旧写者对其旧锁还保持独占，仍能覆盖新记录。
- 宿主所见目录被移走，同名目录重新创建。旧写者向退役目录提交，返回新鲜回执，用户在预期位置找不到该操作。
- 旧日志被移走，另一个文件占据原位。旧写者没有发现替换，覆盖新文件。

用户在切换工作区、重启接回会话或恢复备份时，不应得到错误提交确认或基于错误历史执行已批准操作。P03.1b 负责本机同一写者的提交完整性。P07 还要核实控制代次与成员，P03.2 对执行前的撤权和业务工作区另作检查。此处的会话存储目录与用户项目目录是两条边界。

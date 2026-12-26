# H06 · 选择后的写者交接

[P03.1f 设计](../../proposals/session-resume.md) · [只读发现](discovery.md) · [评审](../../reviews/harness/resume.md)

核对 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/harness/session-discovery-continuity.md。Merge and selection rules 区分权威记录和兼容副本，拒绝将身份冲突解释成唯一可续会话。Product projection 在核实选中历史后才准备恢复，预览后重新核对来源。与 J04、J18、J19 及任务 B 有关。没有读取 Python 实现、测试或示例。

Rust 78d7e0d5d 的 H04 可核实历史版本，但返回值没有写者准入意义。旧的 Session::open 同时服务创建和重开，可能在记录和标记均已消失时新建空日志，也可能抢先中断另一个新版本的执行。先预览再 open 最后比较修订已经太迟。即使内容完全相同，写者身份也不能从旧摘要推断。H02 要求固定目录、标记及发布实体，H03 要求中断后仍由原执行者核实外部效果。

本节点只接管已获准的单个规范来源中有完整标记和日志的会话，不自动修复标记，不依赖标题。兼容库、导入和删除不应复用此入口。多工作区授权、资源装配、实际调用方持有的控制代次、模型及终端的附着仍须独立核验。没有授权时至多查看已许可的历史。

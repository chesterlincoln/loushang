# Harness 的会话与执行基准

对照 [zhnt/loushang lane/gui 0ab5bc1c26d9](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness)。下列文件与 a52b07cee197 对应版本一致。仅根据上游设计和实现记录，未读取上游测试、示例或历史 Rust 代码。

| 证据 | 上游语义 | Rust V1 取舍 |
| --- | --- | --- |
| host-turn-session-orchestration-core.md | 宿主轮次、队列、取消和协调归通用层，产品保留控制策略 | 单会话串行写入，Agent 仍持有唯一循环。受理、等待审批、待核实与结束必须可追读 |
| agent-transcript-lifecycle-boundary.md | 产品决定工作目录与持久化选择，通用层组装、恢复、释放 | 使用宿主提供的私有状态目录，绑定产品、规范化工作区身份和模型。历史恢复不能执行工具，不能继承审批 |
| tool-governance.md | 公开工具、选择意图、策略与单次模型计划分别判断，调用开始前复查。上游仍有过渡路径 | 缺少授权即拒绝。首次发布不开放任意第三方代码，插件与内置工具均逐次复核。产品控制选用，Harness 控制执行资格 |
| key-designs/native-approval-journal-convergence.md | 重放与冲突检测可复用，决定的业务权限不属于存储 | 以操作 ID 和原始动作判断重放。只有当前宿主通过资格检查才能提交意图，重放返回原序号但不能产生新许可 |
| key-designs/ordinary-orphan-recovery-convergence.md | 实际根身份、持有者和过期租约须分别检查 | 进程级独占写锁，重启复查工作区和历史。无回执的意图标待核实，等待用户检查实际结果。普通历史与工作验收状态分离 |

不移植历史 JSONL 数据，也不把上游特定平台的处理顺序直接变成 Rust API。节点 H01 验证受信宿主使用的事务日志，H02 验证运行时审批和能力装配。目录隔离、命令沙箱与具体 Coding 工具单独验证。

# 19 多 Agent 协作

主 Agent 可以把彼此独立的调查交给多个子 Agent。例如，一个核对接口改动，另一个检查测试覆盖。主 Agent 接收各自结论，再向用户说明哪些问题已证实、哪些仍缺证据。

直接发起委派的是父 Agent，整棵任务树的起点是根 Agent。并发上限统计树中尚未关闭的 Agent，包括根节点。子 Agent 完成一次运行之后，关闭前仍占用名额。

## 委派过程

1. 父级提出子任务，明确目标、上下文范围和可用工具。Harness 检查限制并登记任务，根 Agent 可跟踪整棵任务树。
2. 子 Agent 默认使用隔离的上下文。允许分叉时，固定历史位置和过滤规则，从同一位置得到一致的逻辑输入。
3. 子 Agent 通过同一套预备运行接口进入 Agent 循环。审批请求向上转交给根 Agent 的交互入口。
4. 创建与执行采用异步方式。父级接收完成通知，等待时监听自身输入变化，不必反复查询每个子 Agent。

## 共享工作区的代价

| 方式 | 谁能立即看到修改 | 交付方式 |
| --- | --- | --- |
| 与父级共享当前工作树 | 所有使用该工作树的参与者 | 文件修改直接可见，应事先划清写入范围 |
| 子 Agent 独享工作树（分离 HEAD） | 对应的子 Agent | 交回不可变补丁，父级决定是否采用 |

基准设计的首个执行器覆盖上述两种方式。独立分支和组内共享分支是扩展方向，均需要独立工作树。只创建分支不能隔离同一目录中的并发修改。多 Agent 组件保管工作区租约和制品引用，由 Coding 对接 Git 操作，委派本身不会自动提交或合并补丁。

## 结束与关闭

如需捕获工作区快照，在规定范围内完成捕获或记录失败、超时，然后提交终态。后续清理失败单独报告，不能反转已提交的结果。运行结束后，尚未关闭的 Agent 仍可能接收新消息。关闭后不能再向它投递。

子任务完成只说明这一项委派有了结果。是否足以交付，交给产品与 [目标推进与工作验收](20_goal_execution.md) 中的规则判断。

**设计依据**　[多 Agent](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/README.md) · [子会话](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/child-session-composition.md) · [工作区协作](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/workspace-collaboration-and-git-handoff.md) · [上下文分叉](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/context-fork-boundary.md) · [限制与视图](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/limits-and-projection-boundary.md) · [运行句柄](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/run-handle-boundary.md)

---

[← Workspace 与资源操作](18_workspace.md)　·　[目录](00_index.md)　·　[目标推进与工作验收 →](20_goal_execution.md)

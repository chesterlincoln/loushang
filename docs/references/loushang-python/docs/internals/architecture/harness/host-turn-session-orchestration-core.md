# 宿主对回合与会话的协调

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/host-turn-session-orchestration-core.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/host-turn-session-orchestration-core.md)（机器辅助翻译）

## Harness 的职责

`loushang.harness.runtime` 负责：

- `TurnOrchestrator` 按顺序执行拦截、预检、运行期间排队、运行前准备、消息构造、排空待处理输入、启动钩子、报告受理结果及委派执行。
- `TurnInputQueue` 将通用输入台账与注入的投递队列结合，保持快照、通知、消费、清空及继续轮次等操作的先后顺序。
- `RetryCoordinator` 管理尝试状态、指数退避、同一时刻仅执行一次的延迟等待、取消句柄、等待方完成通知、重试耗尽和委派续执行。

`loushang.harness.host.routing.PayloadEventRouter` 仍是外层适配工具，不限定载荷内容，也不属于执行、排队或重试状态机的核心。

现有的 `loushang.harness.context.CompactionCoordinator` 仍然是唯一的通用压缩单飞生命周期。Product 压缩适配器重用它，而不是引入平行的宿主压缩状态机。

`loushang.harness.resources` 负责轮询文件系统快照，刷新时依次执行
`prepare -> load -> discover -> commit`。同步入口拒绝异步驱动器，避免留下未经等待的操作。异步入口兼容新旧两种运行时发现接口签名。

`loushang.harness.extensions.ExtensionRuntimeCoordinator` 负责：

```text
reload request
  -> invalidate captured contexts
  -> refresh resources
  -> build and bind runtime capabilities
  -> emit Product-supplied session start event
  -> synchronize diagnostics
```

它还拥有刷新保护机制，失败封装，绑定刷新顺序以及上下文失效委派。Product 适配器供应事件值，诊断记录和绑定内装。

`loushang.harness.runtime` 负责：

- `SessionOperationCoordinator` 负责串行处理准备、取消、替换、激活、提交后回调、按阶段报告失败及未提交候选项的回滚。
- 排他性文件导入装配和清理，不作 Product 会话记录解释；
- 异步替换回调校验和回调排序；
- `NavigationTransactionCoordinator`，它拥有一个在提交，成功，失败之前的活跃中止作用域和确定性以及最后的清理排序。

`SessionOperationCoordinator` 组成了现有的 `SessionTransitionHost`。候选项准备期间的取消或替换清理一个未提交的候选项，并上演文件，没有将取消错误分类为 Product 运行时失败。激活和后提交失败在新候选项成为当前值后仍然传播，与被接受的会话状态转换契约相匹配。

`SessionTransitionHost` 也暴露了后释放无效通知。它们在之前的会话被处理后运行被清除，而现在的槽位被清除，但在候选项激活之前。与现有的主机和在生效前订阅的回调不同，这些通知是非 veto 观察者：普通的观察者失败被隔离，所以清理投影在旧的运行时已经发行后不能将一个状态转换卷回。取消仍在传播。观察者可以安排较晚的状态转换，但直接相同的任务替换或处置重入因外候选项尚未达到激活而被拒绝。

释放边界围绕其不可逆的步骤进行分割。Product 在释放回调和 primary/before 之前无效回调运行，而旧会话仍然在流传，可能否决状态转换。在他们成功后，宿主在调用会话处置器之前就清除了当前的槽位。因此，处置者失败或取消在不重印可能已经部分或全部完成的对象的情况下进行传播；一个未提交的候选项仍然被 `SessionOperationCoordinator` 卷回。

`loushang.harness.session.SessionLifecycleRuntime` 是这两个原语之上的更高层次的活跃会话配置。它供应常用的 new/restore/fork/import/dispose 事务并接受 Product store/hooks。它的默认 `ForkProfile` 只支持 `at`；Product 可以注入额外的分叉位和一个解析器而不将 Product 会话记录语义注入 Harness。参见 [Session 生命周期 Runtime 边界](session-lifecycle-runtime-boundary.md)。

## 产品职责

Coding 和未来 Product 适配器保留：

- 具体消息构造，输入转换，Product 预检决策，提示词，技能，启动前为钩子载荷；中性斜拉片现在位于 `loushang.harness.commands`；
- 重试错误分类，重试默认值，Product 事件以及用户化的失败措辞；
- 压缩阈值，精确汇总提示词，模型调用，会话记录变更，交付物和继续执行策略；
- 扩展事件和决策模式、绑定内装物、激活和权限策略、诊断编码以及补救；
- 会话标题和条目编解码器，JSONL 兼容性，存储根目录，cwd 恢复，导入验收策略，summary/index 字段，保留；
- 具体 fork/tree 目标，分支简表代次和交付物，命令，control/model/auth，通道和 UI。

`AgentSession` 仍为 Coding 装配根型和公 Product 外观接口。`AgentSessionRuntime` 仍然是 Product 适配器用于具体载荷解释，扩展事件，诊断信息，根目录和呈现。可重复使用的活动会话事务和生命周期状态现在在 `harness.session.SessionLifecycleRuntime` 中存在。

## 范围之外

Harness 没有：

- 执行或导入的 Agent 循环或 AI message/model 类型；
- 解析 Product 命令或选择可重试的错误；
- 定义 Product 压缩、摘要、交付物或会话记录语义；
- 选择资源激活，扩展权限或 Product 诊断信息；
- 选择会话路径，cwd 回退，保留或索引投影；
- 从顶层的 `loushang.harness.__all__` 中曝光这些符号。

## 依赖边界

- 编排核心不导入 AI、Agent 实现、Coding、Product、Method、Work、Channel 或 TUI 实现。
- Product 适配器不保留被转移的状态机中的第二架实现。

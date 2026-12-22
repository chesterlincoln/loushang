# 会话生命周期管理

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-lifecycle-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-lifecycle-runtime-boundary.md)（机器辅助翻译）

## 设计目的

`loushang.harness.session.lifecycle.SessionLifecycleRuntime` 负责将当前活动的 Product 会话替换为另一个会话的通用事务。它与 `AgentTranscriptLifecycle` 分工不同。会话记录生命周期组件绑定一份持久化记录，此处的运行时则负责在已绑定的 Product 会话中确定当前活动会话。

运行时支持新的，恢复的，分叉式的，上演文件导入，外建置置换和处置。它构成现有的 `SessionTransitionHost` 和 `SessionOperationCoordinator`；它不引入第二个锁，替换协议或会话记录仓库。

`AgentTranscriptSessionRuntime` 是以上事务运行时的可选 Agent 会话记录配置外观接口。它与 `AgentTranscriptDirectoryRuntime` 结合了 `SessionLifecycleRuntime`，暴露了标准活动会话操作和当前会话引用解析。它不选择存储，会话记录绑定，Product 钩子，分叉式解释或呈现。

## Harness 的职责

Harness 负责：

- `SessionLifecycleTransition`，中性请求上下文传至 Product 钩子。它携带生命周期原因，不透明元数据，source/target 会话引用和分叉请求事实而不解释 Product 载荷。
- `SessionLifecycleStore`，Product 提供端口用于创建，还原，分叉，cwd/session 引用和当前叶子选择。
- `SessionLifecycleRuntime`，其序列化为：状态转换取消，候选项构造，候选项准备，释放，激活替换回调，回滚，失败报告以及最终处置。
- 通过共享的运行时中转辅助函数，实现文件导入职责归属和清理级。
- 一个保守的默认 `ForkProfile`：它的默认位置是 `at`，它只支持 `at`。
- 可配置地注入 `ForkProfile` 和 `ForkTargetResolver`。Product 可以增加位置，并按自身的树结构和载荷语义解析这些位置。
- `resolve_fork_target`，它拥有可重复使用的 `at`/`before` 语法和父级目标选择，而一个 Product 只提供它的边界谓词，父级存取器以及可选的载荷投影。
- 常见的缺失- cwd 决策形状：错误 by 默认或由 Product 选择的回退 cwd 当请求该策略时。
- (a) 立即恢复和分阶段恢复共用的候选项路径恢复；因此，cwd 校验，回退重试和处理一个无效的第一候选项不能在两个发布模式之间漂移。
- `PreparedSessionLifecycleOperation`，一种未发布的候选项租约，其中止为幂等的，其消费最多成功一次。
- `AgentTranscriptSessionRuntime`，它用会话记录 directory/index 操作构成一个已经配置的生命周期事务。它不拥有额外的替换状态或生命周期锁。

默认分叉的解析器只选择所提供的记录。它从未读过消息角色，提示词，摘要，分支或 Product 树载荷。

## Product 绑定契约

Product 在组装其运行时时提供 `SessionLifecycleStore` 和 `SessionLifecycleHooks`。存储可以绑定一个文件，数据库，远程或混合 transcript/session 提供商；Harness 拥有没有根目录，数据库连接，Redis 客户端，文件名常规或保留策略。

钩子保留所有 Product 效果：

- (a) 状态转换事件和取消决策之前；
- 候选项准备和运行时激活；
- 关闭事件及 Product 特有的清理工作；
- 后提交回调，索引更新，诊断信息和 UI/channel 投影。

`metadata` 为不透明到 Harness。它让一个 Product 携带回调选项，诊断的细节或通道——特定的说明，而不为每个 Product 关注事项增加一个共享的字段。

Coding 是第一个配置。它配置：

```text
default fork position: before
supported positions:  before, at
```

它的解析器将 `before` 解释为"在用户消息记录之前的分叉"，返回 Coding 呈现的选定用户文本，并拒绝其他载荷类型。这个解释，Coding 扩展事件，会话头，cwd/path 策略，索引策略和 JSON/RPC/TUI 投影仍然是 Coding 代码。普通的 Coding `fork_session`/clone APIs 仍然可以明确通过 `at`。

## 顺序与失败规则

替换操作时，运行时执行：

```text
lock
  -> Product before-transition decision
  -> Product store candidate
  -> Product candidate preparation
  -> Product before-release
  -> invalidate/dispose previous
  -> activate/rebind candidate
  -> Product after-commit effects
```

分叉目标查找，位置校验以及目标解析发生，同时保持相同的状态转换锁。重叠的 new/restore/fork 操作无法观察到一个已清除的活跃槽位或由不同的状态转换选择的分叉条目。

取消发生在候选项创建之前。候选项准备或替换失败处置未提交的候选项，并清理复制的导入文件。Product 可以报告阶段感知失败到 `on_failure`。提交失败在新会话是时空后进行传播，与现有的会话操作契约相匹配。

在未发布候选项的情况下启动后，准备恢复释放状态转换锁。只有在活性会话仍然是准备期间观察到的会话时，消费才重新获得相同的事务锁和提交。如果另一个状态转换先胜，则舞台候选项被处置，消费失败；重复消费或中止调用不能两次发布或处置。

未知的 Product 记录和会话记录回放并非生命周期关切；它们与 `harness.conversation` 和可选会话记录配置并存。

## 依赖规则

`harness.session.lifecycle` 可能只有导入 Harness 运行时原语。它严禁导入 Agent，AI，Coding，另一个 Product，存储执行，扩展，Work，Method 或 UI。因此，它适合 Product 的会话对象不是 Agent 会话。

`harness.session.transcript_lifecycle` 可能依赖于中性生命周期运行时和可选 Agent 会话记录目录配置，但不得依赖于 Coding 或另一个 Product。外观接口被刻意不放入 `harness.transcript`：仅 directory/catalog 职责归属并不意味着职责归属主动会话替换。

`loushang.harness.session` 仍为可选的配置软件包，不从顶级 `loushang.harness.__all__` 导出。

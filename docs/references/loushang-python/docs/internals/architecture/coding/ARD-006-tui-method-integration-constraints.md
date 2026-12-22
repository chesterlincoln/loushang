# ARD-006: TUI + Method Integration Constraints and Preconditions

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/ARD-006-tui-method-integration-constraints.md)

## Method 与交互式 TUI 的边界

非交互式 Method 执行与托管 SDK 的能力各有适用范围。TUI 只有在能保持同一交互会话、呈现步骤状态并处理步骤级干预时，才能支持 Method 执行。命令行不得通过强制改变模式绕过互斥约束。

- Method 描述步骤与验收条件，Product 负责绑定运行，HarnessWork 保存步骤事实。
- 步骤状态来自 `WorkEvent` 和 `WorkPlanRun` 投影。对话历史和工具输出仍由会话负责。
- 不得逐步骤重启 TUI、将提示词注入当成步骤执行，或直接遍历准备好的回合绕过交互状态机。

## 交互设计目标

以下描述集成后的交互语义，不能据此推断所有入口均已支持。

#### Method Step 进度指示

```
┌─ Method: refactor-extract-service ─────────────────┐
│ Step 2/5: Identify extraction boundaries           │
│ [=====>                    ] 40%                   │
└────────────────────────────────────────────────────┘
```

或更轻量的 footer/status 集成：

```
Status: Running • Step 2/5: Identify extraction boundaries • 3m 12s
```

#### Step 状态转换可视化

TUI transcript 中每步的开始/结束应有可辨识的标记：

- `WorkStepStarted`：在 transcript 或 method status layer 中插入 step divider，显示步骤标题和约束
- `WorkStepCompleted`：标记步骤完成，显示验收结果
- `WorkStepDeviation` metadata：高亮显示偏离信息，提示用户干预
- `WorkStepFailed`：错误标记，提供 retry/skip/abort 选项

#### Step-Level 干预

当前 TUI 的 abort 是整轮 abort（取消当前 `session.prompt()`）。Method 打通后需要：

- **step cancel/abort**：取消当前步骤，记录 step/plan 状态；不隐式回滚 transcript、文件系统或工具副作用
- **step steer**：在当前步骤内发送 steering message
- **step retry**：以新的 step attempt 重新执行当前步骤；如需回到步骤开始前状态，必须依赖单独的 checkpoint/transaction 设计
- **plan abort**：取消整个 method plan

这些操作通过 TUI 的 composer/surface 系统暴露，不直接操作 `AgentSession`。

#### Approval Gate

Method step 可声明 `approval_gates`。TUI 需要：

- 在 step 开始前或特定工具调用前显示 approval 请求
- 提供 confirm/deny/edit 选项
- 记录 approval 结果到 `WorkEvent`

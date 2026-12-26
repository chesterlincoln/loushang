# Agent · 观察运行状态

[用户任务](../../baseline/agent/observation.md) · [观察契约](../../proposals/agent-observation.md) · [示例](../../../examples/agent.rs) · [回归](../../../tests/agent_monitor.rs) · [评审](../../reviews/agent/observation.md)

执行 `cargo run --example agent -- --observe`。示例查询图书馆开门时间。调用者用 observe 取得驱动任务和只读 RunMonitor，再以 join! 同时等待任务和观察者。仅等观察者不会让驱动任务前进。无需观察时仍可使用 run 和 continue_after_reply。

- EntryPoint::Run 用于已提交输入或完整工具结果，AfterReply 用于已核实完成的回复。观察者只读本次运行，不持有取消或审批能力。可信宿主继续经 display 接收有内容的增量。
- snapshot 取当前进度副本。next 按 sequence 消费保留的状态，含初始 Ready。每个克隆从当前读取位置独立前进。最近 64 项共享保留。跳号时重取快照，快照可能领先尚未读取的事件。刷新界面后跳过已显示序号及之前的通知，避免界面退回旧状态。不会回填过期记录。
- Preview 不能确认模型成功。ReplyCommitted 只说明回复已提交。ToolDispatched 可能仍在等审批。ToolReturned 是宿主端口的实际返回，已拒绝也可以返回 Continue。执行证据、结果原文和检查结论要向有权提供它们的层查询。
- [等待与收尾](06-wait.md)启用时，Waiting 表示拟结束时调用宿主等待，Settling 表示退出前开始收尾。二者都可能立即返回。显式等待工具仍走普通的工具事件。
- 最后一项 Finished 携带报告中的退出原因。所有保留项读完后 next 返回 None，快照仍可读。Abandoned 表示驱动任务被丢弃，不能据此确认进程停止或结果，也不能直接重试。正常取消应通知驱动者并继续等到它返回。

唯一发送方由驱动任务持有。内部 watch 保存最新状态和至多 63 项前序状态，读取在锁内只复制一项，不向调用者暴露借用。工作计数直接取自运行报告。取走发送方后发布终态，提前析构走另一条放弃路径。原有入口不创建队列。当前 Failure 与嵌套的 AI CallError 都是无原文的分类，将来新增错误载荷必须重审观察可见性。这里的顺序只在一次运行内有效，不能用来恢复会话或判定交付。

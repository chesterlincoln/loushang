# AG03 · 只读观察一次运行

[用户需要](../baseline/agent/observation.md)。现有 run、continue_after_reply 和 Host 保持可用。希望给观察者独立权限时，使用 `agent::observe(host, limits, cancel, EntryPoint) -> (impl Future<Output = Report>, RunMonitor)`。EntryPoint 为 Run 或 AfterReply，沿用各自的[输入前提](agent-inputs.md)。调用者必须持续驱动返回的 future，调用 observe 本身不启动后台任务。观察者没有宿主、取消句柄、模型、原文、内部身份、工具参数或回写途径。每个句柄只跟随这一次运行。

## 顺序与可见性

Progress 含 sequence: u64、turns: u16、tools: u16 和 phase: Phase。计数与 Report 相同。编号从零逐项加一，在本次运行内排序。无跨次比较或持久恢复含义。

1. 初始为 Ready。首次驱动发出 Started，含零轮、提前取消以及空续接。每个来源交付成功且有输入后发 InputCommitted(InputKind)。有下一轮才发 Preparing，计数仍是此前实际采样数。
2. Sampling 表示已进入一次模型调用，turns 已增加。受信宿主仍从 display 取得原始事件。监视者仅收到 Preview，不带内容，预览不能确认成功。模型未确认或提交被拒绝时不报告已提交。提交成功才发 ReplyCommitted(ai::Stop)。
3. 每项工具进入执行端口前发 ToolDispatched，tools 计入该项。它可能正在等待审批。端口返回后发 ToolReturned(Result<Control, Failure>)，拒绝也可构成已提交的结果，不能据 Continue 判定测试通过。进程内部进度、授权和执行凭证仍须向宿主查询。
4. 完整驱动到返回时，最后一项为 Finished(Exit)，与报告一致。未驱动或中途丢弃 future 记 Abandoned，不声称原工具已经停止、已提交或可安全重试。正常停止应发取消并继续驱动。观察端掉线不改变执行。

RunMonitor 可 Clone，复制当前读取位置。snapshot() 返回最新 Progress 的独立副本，不移动读取位置。next().await 按顺序返回尚在保留范围内的下一项（含 Ready），结尾读尽后返回 None。取消等待不消费事件。各观察者独立，慢读者最多回看最近 64 条，发现编号跳跃应重取快照，不能补造结果。终态保持可查。舍弃每位观察者都要同步确认的方案，避免慢端拖延工具收尾。只留一份最新值又会让正常读者无法区分很短的阶段。

验收覆盖同步和慢观察者、复制和断开、零轮、空续接、取消、流中断、提交失败、工具拒绝和未知、未驱动和在途丢弃。比较有无观察的外部结果。示例通过公开接口把读者与运行者分开，验证最终报告和可见范围。

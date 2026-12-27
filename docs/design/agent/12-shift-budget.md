# Agent · 盘点中改要求、补读进度与核对余额

[接入准备](11-host.md) · [输入与观察依据](../../baseline/agent/r12-13.md) · [额度依据](../../baseline/agent/r14.md) · [评审索引](../../reviews/system/launch.md)

在 Linux 仓库根目录运行 `sh scripts/check-agent.sh --consumer`。与 R11 共用 [desk 工程](../../../scripts/agent-consumer/Cargo.toml)和[检查脚本](../../../scripts/agent-consumer/check.sh)，需要 GNU timeout、sed、diff 和 /dev/full。按接入准备复制完整的 desk 工程并生成锁文件后，也可在 client 中运行下表命令。三个示例都用本机离线模型与受信的单进程宿主，无需账号。

| 操作 | 正常输出与核对 |
| --- | --- |
| [cargo run --frozen --example counter](../../../scripts/agent-consumer/examples/counter.rs) | 先答“已复核，共7件”，再给出“库存日报”。[五项输入契约](../../../scripts/agent-consumer/tests/inputs.rs)另核收据、取消和切换。 |
| [cargo run --frozen --example watch](../../../scripts/agent-consumer/examples/watch.rs) | 提示缺口和快照刷新，确认完成并读过两个库区。[四项观察契约](../../../scripts/agent-consumer/tests/cursor.rs)区分刷新、断开、取消与丢弃。 |
| [cargo run --frozen --example budget](../../../scripts/agent-consumer/examples/budget.rs) | 纸已查、墨待核、笔未派发。核实后还可用一轮、一次工具，答“纸有货，墨缺货，笔未查”。[八项余额契约](../../../scripts/agent-consumer/tests/budget.rs)核逐笔事实。 |

脚本在空环境和空目录中逐行比对上述示例、[首个工单](11-host.md)、[分库停止](13-audit.md)和[角色交接](14-roles.md)的输出。在临时库中关闭流式回复后复跑 budget 及其八项测试。**两类失败是预期反例**。各示例写满设备时须退出 1 并报告 ENOSPC，临时程序误引 Harness 须因 E0432 编译失败，Cargo 退出 101。脚本核对成功才返回 0。显示失败不能授权再次派发。

## I12　工具在执行时仍可排队

[输入协议 Q1–Q3](../../proposals/r12-13.md) · [输入收据](../../../scripts/agent-consumer/src/shift/inbox.rs) · [盘点宿主](../../../scripts/agent-consumer/src/shift.rs)

用 Gate 的两个通知分别表示已进入首笔查询和允许继续。登记输入、撤回旧要求后释放查询，登记失败则请求取消并继续轮询至报告。宿主在短临界区按身份核销，按来源取一项。通知不可撤回，已撤回或已提交的项重投只返回原收据。切换任务时再查当前任务有无晚到输入，有冲突就保留并报告 Policy。锁不可用时报告 Storage。

[同一个循环](../../../src/agent/drive.rs)在首次准备前可取通知，整批完成后取通知和补充，答复完整且无待结责任才取后续。先到的通知会改变消息位置。适配器按角色读取请求和读数，宿主从最近的助手提案中核对当前项、参数和派发顺序。收到后续本身不能解除待结等待，见[定向对照](../../../tests/mail.rs)中的 follow_up_alone_cannot_release_wait。等待中取消可能留下一次派发、零次读取和未配对的提案，先找原宿主核实。

完整答复后收到当前任务的通知或补充，用剩余轮次调用 continue_after_reply。复核和注明单位可以分两段按任一顺序提交。答复依据已提交的用户消息和两笔原读数，工具余额为零也能续答。测试同时排入标题，核对两项均已提交、原读数不变、零次新派发、标题仍在队列。

本例固定四个身份、一个任务和一次后续，仅演示按箱计已撤回的情形。R25 接入时另核来源授权、目标代次、同号异参、落盘顺序及重启。

## I13　追上快照后继续读

[观察协议 M1–M3](../../proposals/r12-13.md) · [只读游标](../../../src/agent/monitor.rs)

每次 observe 都要单独驱动返回的 Future。读过 Ready 后为本次运行新建 Screen。它记录显示过的最高序号，跳号时只计算首个仍保留项之前的缺失量，改用最新 snapshot 刷新。快照不移动读取位置，继续调用 next 时跳过已显示序号及更早事件。测试在首次派发暂停时刷新，放行后首个新事件须为执行返回，直至终态不得倒退或跳过。

预览不能证明提交，派发不能证明查到读数。显示以 Finished 所带的实际结果为准，读数查宿主记录。断开全部读者不影响运行。丢弃驱动后只见 Abandoned，不能显示完成。主动取消应继续驱动至报告。跨运行重置、连续缺口和历史查询交 R30。

## I14　把每段用量结回同一张单

[额度协议 D1–D5](../../proposals/r14.md) · [单据与执行端](../../../scripts/agent-consumer/src/budget.rs) · [契约](../../../src/agent/mod.rs)

Ticket 先取走余额，轮次按本段上限缩小，工具按余量发放。提案整批须能放下。已提交的调用 ID 都保留，包括未派发的尾项。新提案即使隐藏了旧消息，重号仍会整批被拒。commits() 统计进入 commit 的次数，包含被拒尝试。要区分拒绝、实际执行和未派发项，逐一对照提案、派发、仓库记录和回执。

每次拿到 Report，按本段轮次和派发次数各扣一次。明确拒查也计派发。工具耗尽仍可纯文本答复，轮次耗尽不取输入。缺回执时先拒绝启动。reconcile 只处理这里可证明的失联形态，从原仓库核实墨，给未派发的尾项记下“笔未查”，重复核对不重做查询。已有读数待答用 run，完整答复后用 continue_after_reply。

已启动的驱动被丢弃后没有报告，即使没有未结提案，剩余量也保持 None，拒绝再发额度。此内存单不提供取证重置。长命令和交接由 R15、R16 接续，受管余额与跨进程取证由 R26、R29 复验。不能用新单或新调用号掩盖旧动作尚未核清的事实。

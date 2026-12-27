# R25 · 让运行中的补充和后续进入实际请求

[现状与取舍](../../baseline/harness/r25.md) · [契约 D1–D5](../../proposals/r25.md) · [离线示例](../../../scripts/queue-consumer/example.rs) · [受信宿主](../../../scripts/queue-consumer/desk.rs) · [独立下游验证](../../../scripts/check-queue.sh)

## I1　新建时选定队列

盘点已经提交。用户希望改成按件统计，还想在结果之后单独索取汇总。两者分别用 Steering 和 FollowUp。补充优先，即使汇总先到也要等当前答复完整结束。撤回需要另一个操作号和原件编号。受理、收录、实际尝试与送达各有自己的证据。

受信宿主按 [R19](40-first.md) 先固定独占新意图，记下操作者、账户、登记根、控制代、完整绑定、目标配置、首条和队列选择。随后调用 [inputs::create_first_with_inputs](../../../src/harness/session/inputs/drive.rs)。新入口保留原先的首条限制。调用和同步回调都在存储工作线程执行，持锁期间不得重入或等待用户决定。

1. [安装过程](../../../src/harness/storage/discovery/create.rs)复用首条校验和内存 apply。目录分配锁下核三名均空，预留锁、队列和主日志三个目录项。全目录最多 4096 项，最多 256 个候选，主日志合计至多 32 MiB。目录分配锁只管分配，既有写者增长和其他文件仍由宿主协调。
2. 持有会话写锁后，先不覆盖地发布空队列，同步、复核后调用 save。宿主把空队列身份、位置零、摘要与该意图独立持久保管。再核队列字节，只发布一次含唯一 Begin 的初始日志。同步目录及完成标记，复核原件，再交出 Queued。中间可见文件不保证成功。两份文件及独立保管之间没有跨存储事务。
3. 用 session() 核绑定和原首条，核 checkpoint() 与启用证明一致，独立保管主历史检查点和成功回执，才可启动。写者不得重造。退出或失联后按 [R21](42-continuation.md) 复核，不能再次执行原首条。

任何阶段出错都保留占名和已写事实。Conflict 只表示占名，Busy 只表示争用，其他存储错误按原分类核查。只有空锁时，两个首次受理入口均拒绝重建。[H08](10-creation.md) 所述的底层 Session::open 可能另建空会话，无法证明首条或启用，严禁用于回查、补建或降级。已留下队列但无完成标记时，底层恢复也拒绝。旧 create_first、Run 和受管续接入口不更改选择。

## I2　收件和唯一执行循环

- 先逐笔冻结请求。运行前用 Queued::change，运行时由 collect 在 Agent 给出的机会内同步接收已到件，用 Inbox::change，回调返回后借用结束。两处共用 permit，先核原主体、控制代、来源、配置和目标撤回权限。确认后独立保管最新完整队尾再答复。最长 4096 UTF-8 字节，至多 64 笔提交，重试、撤回和叶的规则见 [HIN01](11-queue.md)。
- 调用 Queued::drive 时交出写者。先核唯一 Begin、队尾、当前许可、模型、严格配对与审批期限。与旧入口共用 [Run 的执行段](../../../src/harness/runtime.rs)，仅 [Agent](../agent/12-shift-budget.md) 决定本轮预算和检查顺序。没有新一轮 start。工具整批完成后只收补充，完整回复后才有后续机会。切换到后续时若新补充到达，以 Policy 停止，不越过它。系统邮箱另管。
- 按来源找最早可用项。authorize 在取件后核完整原单、代次和当前接收许可。复权并检查取消，再由同一写者 [commit_input](../../../src/harness/session/inputs/commit.rs) 校验原视图及整条请求并写主历史。Input 引用是唯一核销点。重新读取队尾，核最新主序、完整记录与叶，通过 Interaction::committed 交给宿主，复核 verify 后才追加一条用户消息。下次送交前再核写者与队列。每次真实外发仍须由宿主核实际接收方和历史授权。
- 独立进度保存失败须锁定 Storage，collect 丢失队尾确认同样返回 Storage。运行中的 Storage 直接返回外层失败，不补写 Finish，不交报告也不重新分配余额。若 Finish 已落盘而确认失败，保留该记录。其他可正常结束的故障核 Report.exit。取消须等清理，进程停机不会代写收尾。按 D4 逐笔核证并获准后才可写中断。

## I3　复验与边界

在 Linux 仓库根运行 `sh scripts/check-queue.sh`。脚本从白名单依赖构建独立工程，执行[契约测试](../../../scripts/queue-consumer/contract.rs)与示例，核错误出口和禁止的依赖。示例仅用合成数据、单用户和内存进度验证 API，不能用于恢复真实业务。

- `cargo test --frozen --test queue_creation --test first_admission` 核[临界容量与保管](../../../tests/queue_creation.rs)。另跑 `cargo test --frozen --lib harness::storage::discovery::create` 核同步失败。
- `cargo test --frozen --test queue_tools --test sampling_group` 核[完整工具批](../../../tests/queue_tools.rs)。两个只读调用都写入结果才收件，补充和后续分别落在主序 5、7。逐条比对三次离线请求，包含原助手、两次结果和新消息。
- 沿用队列 v1、带引用的主历史 8 和受管格式 9。未承诺 Python 数据互通。断电、多份证据同时回滚、恶意同账号、独立保管服务、真实模型送达及四端操作仍按 D5 分别核验。

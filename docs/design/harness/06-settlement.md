# P03.1c · 原执行方确认

[协议与取舍](../../proposals/session-settlement.md) · [上游依据](../../baseline/harness/settlement.md) · [评审](../../reviews/harness/settlement.md) · [示例](../../../examples/session.rs)

## 宿主使用

1. 将批准记入受信 Session，只有新回执的 permits_execution() 为真时才可能启动。将 take_execution() 的唯一返回值交给本次执行的责任方。启动前仍要核对权限、版本及取消，既有在线执行者的正常结果继续走 Result。
2. 若与写者失联，原执行方保留凭据，完成回收。仅在确定未启动、成功、失败或取消后调用 confirm。若失去执行方或无法核实是否已清理，保持未决。不能根据 UI 通知、文件变化或取消请求填入分类。
3. 重开后若为 Unresolved，通过 reconcile 提交原执行方报告。若出现 Io，丢弃原写者，保留同一 Confirmation 和操作 ID。重新打开并核对原操作。重复调用成功时 fresh 为假且没有新的执行许可。若返回 Stale，检查会话是否属于原来那份存储与历史。不能向副本重派任务。
4. Settled 结束中断的批次，不写 Finish。后续新输入从 Idle 启动，不复用这一批的工具 ID。

独立试用 `cargo run --example session`。示例中的执行者从未启动保存。重开两次，备注后仍需原执行者的 NotStarted，结案后再查一次原回执。测试见 `cargo test --test session` 和 `cargo test --test apphost`。

## 存储与身份

[报告凭据](../../../src/harness/session/settlement.rs)不持有写锁，独立打开只读标志文件并固定目录。两者各持有一个文件描述符，Drop 时关闭，避免文件被替换后复用 inode。另存会话绑定与截至批准的所有记录的摘要。提交前核对写者、来源、前缀，进入原操作去重后再校验状态、调用和决定序号。核对时间与历史字节数成正比，凭据仅保存定长摘要、身份、序号和受限调用名。不可序列化，不能用于跨进程转移权限。

旧格式 1 中含 Resolve 的历史仅可 inspect，原记录中的 Idle 只代表旧版当时的解释，禁止写入，未提供自动迁移。普通格式 1 首次追加 Note 或 Settled 时原子改用格式 2。两版复用同一摘要算法，按事件集校验版本。中断、备注、确认都可使用收尾预留。审批本身占普通额度，备注至多一次，单项备注或确认按转义最坏情况不超过 6 KiB。仍受[单写者](05-writer.md)及私有目录假设约束。

## 客户端

仅当前控制者能通过 resolve 添加备注。应用状态不变，重复备注返回 Stale，重开或增量查询都可判断本次未决是否已有备注。观察者、旧控制者和日志输入不能确认执行。Web、桌面共用 noteRecorded 字段。Rust View 增加 note_recorded，直接构造 View 的调用者需补字段。Action 新增两种事件，穷举匹配者需更新。服务只能显示受信宿主已提交的确认，尚无在线或跨进程的执行者查询入口。P03.2 与 P07 继续接入实际执行者及可恢复记录。

# H08 · 新建空会话

[设计依据](../../baseline/harness/creation.md) · [操作与错误](../../proposals/session-creation.md) · [评审](../../reviews/harness/creation.md) · [示例](../../../examples/session_creation.rs)

受信宿主已获准访问整个来源、为该请求分配并持久保管唯一标识后，调用 `SessionDirectory::scan(path)?.create(binding)?`。成功得到空会话的独占写者。只有新建权限时也禁止调用能恢复旧状态的 Session::open。列举权限不能替代新建权限，写者本身不能替代执行授权。用 `cargo run --example session_creation` 演练两个同名项目的重号检查。重复抵达仅为故障演示。

- 只支持已确认的本机私有目录、Linux 文件锁和 procfs。与 H04 共用目录检查及 4096 项上限。每次相对已固定来源重新打开目录，使用独立的打开文件描述对该目录做非阻塞排他锁。仅在创建期间持有，串行核对同来源的名字与余量。不阻塞既有会话的写者。其他命令和临时文件仍可能占用目录项，预留容量由宿主管理。
- 对日志、标记及独立输入队列检查名称占用，包含链接和非普通文件。私有临时标记先锁定再以不覆盖方式发布，写者锁随文件交给返回的 Session。完整 v1 空日志先同步，再以不覆盖方式发布。同步目录后才将标记置为完成并同步。发布前后复核来源、标记及已写字节。禁止绕过此协议并发分配、删改和替换文件。不能抵抗恶意同账户或全目录回滚。
- Conflict 表示名称占用，不证明是谁创建的。Busy 表示占用。[H02b](13-release.md) 在持有者释放时主动解锁，若解锁失败或未运行析构，子进程的被动副本仍可能延长占用。出现失联、Io 或留下占位时，保留原请求，不自动重发、删除或另建。核实原分配记录和新的 [只读选择](07-discovery.md)，完整且获准才可走 [现有会话接管](09-resume.md)。未完成标记不能接管。即使日志已可见也不代表同步成功。
- 在工作区运行 `cargo test --test session_creation --test session_creation_process` 验证查重、并发和容量，再运行 `cargo test --lib harness::storage::discovery::create` 验证占位、竞争写入及同步失败。分支祖先、权限与真实端首发仍须独立验证。

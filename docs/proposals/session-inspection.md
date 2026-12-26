# H01-R2a · 可信宿主查看已知会话

[依据](../baseline/harness/inspection.md) · [既有状态机](../design/harness/01-session.md)

宿主想知道某个操作是否出现在指定历史、当时走到了哪一步。要求不抢写锁、不创建或修改存储内容、不恢复执行、不发出许可。把打开方式改成布尔参数仍会交出写者类型。复用 open 后复制也会改变状态。因此提供独立入口。

- Session::inspect(dir: impl AsRef<Path>, binding: &Binding) 返回 Result<Option<SessionSnapshot>, Error>。受信进程提供稳定父路径和已存在的本用户私有目录。会话名与绑定限制同 open。无日志也无锁标记返回 None。只有已建标记时缺日志报 Corrupt，初始化中只有空锁报 Busy。已有完整日志按自身内容判断，读取无需锁文件，不修复缺失的标记。
- 快照独立持有数据。binding() 返回 &Binding，state() 返回 &State，revision() 返回记录数 u64。since(cursor: u64) 返回 Result<&[Entry], Error>，只含序号大于游标的记录。游标越过末尾报 Invalid。find(op: &str) 返回 Option<&Entry>，按原操作 ID 精确匹配。重试前须比较完整请求，查询未命中不能推断执行失败。快照不随写入变化。
- 并发读取可能看到提交替换前或后的完整一版。已打开的文件失去链接时可报 Busy，重新读取即可。无锁视图只证明当时可见，不保证另一个进程已经完成同步或外部动作。只读接收 Pending、Executing 原状，显式重开写者才做恢复。读取不返回 Receipt。禁止把记录中的批准当作执行依据。
- 拒绝非私有目录、链接、非普通文件。路径拒绝 Denied，系统读错误 Io，绑定不符 Binding，超过 32 MiB Capacity，格式版本不支持 Version，其他解码、摘要、顺序或状态错误 Corrupt。维持格式 1 和原有可信本机约束，不处理任意同用户恶意改写。快照不实现 Debug，内容仍可能敏感，禁止直接转发客户端。
- 原型验证只读查询、与活跃写者共存、记录核对和离线预览，正式实现另测异常文件、竞争读取与状态重放。测试和使用示例均只用公开接口，独立工程不链接模型、Agent、执行器、客户端。读取失败不改变写者状态。

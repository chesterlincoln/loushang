# HOST07 · 工作区读取故障

[设计提案](../../proposals/workspace-read-fault.md) · [基准](../../baseline/hosting/read-fault.md) · [评审](../../reviews/hosting/read-fault.md) · [公开示例](../../../examples/workspace_read_fault.rs) · [契约测试](../../../tests/workspace_read_fault.rs)

## 宿主使用

[W01](01-workspace.md) 的 `Workspace::open` 会先读取全部输入。若这一步收到 `Error::Io`，不要向用户索要更大权限。先检查文件系统和运行环境，恢复后再确认原授权、项目位置和输入，重新打开。已取得实例时，`read(path)` 只采样这个目标。指纹、普通提案、[精准编辑](06-edit.md)、检查启动及写入复核需要全量输入，一份只读参考文件出错也要停下。

| 观察到的错误 | 处置 |
| --- | --- |
| Io | 正文读取遇到 EIO、EAGAIN 等非权限类故障，或其他 I/O 环节失败。丢弃本次样本，不能由错误断言文件损坏、丢失或许可改变 |
| Denied | 核对准入、路径、文件类型、系统访问权和文本条件。正文读取遇到 EACCES、EPERM，采样字节不满足 UTF-8 或稳定文本包含 NUL 均可收到此类 |
| Conflict | 检查根身份、对象、长度、时间、批准版本或锁竞争，保留用户改动。消失或链接路径也可能先报 Denied |
| Limit | 核对初始单文件 256 KiB、合计 4 MiB 和 64 项授权限制 |

使用 `cargo run --frozen -p loushang --example workspace_read_fault`。示例初次打开出错会直接返回错误。打开成功后演示已授权配置正常与被外部程序换成非文本时的提示。示例只显示判断，不输出文件内容。示例进程正常结束表示提示已经处理，不能据此认定每次读取都成功。

## 执行和恢复

- [检查](02-lifetime.md) 尚在启动前重新采样时出错，不持有新检查、没有检查结论。已有待领取检查仍优先返回 Busy。撤权和取消按原入口处理，单次内核 I/O 不保证立即打断。
- [已有文件写入](03-identity.md) 持锁采样、两次全表复核及[末次目标重读](16-save.md)均可能遇到读取故障。此时未发布，退出时释放锁和暂存资源。进入写路径已清除上一笔的实例见证，独立保存的旧回执仍有效。执行消耗计划。重新审批并记录新意图才可再次执行，即使重新计算的版本相同也不能重放旧批准。
- [Git 观察](04-git.md) 任一轮工作树输入失败，`git::InspectError::Workspace` 保留原错误。[新建](07-create.md) 采样原授权文件时以 `create::Error::Workspace` 传递。执行一旦尝试即消耗新建目标，锁内读取或暂存后复核失败时原名仍可能被他人占用。先核对位置和实际对象，再考虑另行准入。
- 已确认写入后另一次读取失败，不能反推没有写入。遇到 Unknown、回执遗失或上层未决，先核实原意图与实际结果，禁止自动重做。此修正只改变既有文本正文发生非权限 I/O 故障时的分类。公开签名、错误枚举、存储与传输格式未变。

## 采样与校验顺序

[Workspace](../../../src/hosting/workspace.rs) 打开指定输入并检查初始元数据，再限长取得字节。读取报错就丢弃已有前缀，仅 PermissionDenied 映为 Denied，其他返回的读取错误归 Io。Interrupted 可由标准读取继续处理。读取成功才复用原缓冲解码，接着复核长度、变更时间与 NUL。错误不含正文、路径或原始系统消息。

限长读取成功只说明拿到了 EOF 之前或达到上限加一字节时的样本。若最初恰有 256 KiB ASCII，在采样中追加“价”，额外一字节截断该字符，会先报 Denied。改为追加一个 ASCII 字节则解码成功，长度不符返回 Conflict。两种情况都不交付样本。稳定后再读超长文件会在初检返回 Limit。不能仅凭一次 Denied 断定磁盘上的稳定文件编码错误。

## 验证范围

在 Linux x86_64 执行 `cargo test --frozen --test workspace_read_fault` 与 `cargo test --frozen --lib hosting::workspace::read_faults::`。后者含在临时目录建立普通 Git 项目的测试，需要系统 Git、procfs 和支持匿名临时文件的新建环境。[内部故障测试](../../../src/hosting/workspace/read_faults.rs) 仅在测试构建生效，按当前线程指定一次正文读取，无需 strace。独立系统调用注入与跨包探针见评审记录。

[现行 Coding](../../../src/production/coding.rs) 的读取、提案与重新制订计划仍可能统一显示 denied，[只读插件](../../../src/production/coding/extensions.rs) 也可能返回 Denied。执行前的再次审批核对失败会阻止执行，实际写入路径收到 Io 才可能显示该类名。确认写入后重取指纹失败会转为未决。已有变更的工作投影可能因当前指纹不可用显示 Stale。上层仍需在 P06.1 交付更具体的提示，不能将 Hosting 的分类等同于端侧呈现。

# HOST09 · 让项目访问避开宿主私有状态

[上游依据与现状](../../baseline/hosting/private-state.md) · [PS1–5 契约](../../proposals/private-state.md) · [评审记录](../../reviews/hosting/private-state.md) · [只读示例](../../../examples/private_state.rs)

## 宿主接入

两个项目会话可能位于不同目录。即使用户同意读取整个项目，宿主也要防止项目授权覆盖当前或旧会话。使用 Linux 本地的 `loushang::hosting::WorkspaceRoots`，在读取项目、显示授权或打开会话前，先从受信部署记录取得项目、活动目录和所有须保留的私有位置。旧记录、其他并用的状态目录都要计入。若清单不全、私有位置失踪、旧会话已在仓库中或需要迁移，停止准入，先由宿主核实。仓库、模型和插件均不能改写清单。

1. **建目录或重开。** 只有明确授权首次建目录时，才调用 `WorkspaceRoots::initialize(project, active, retained)`。首次选择已有位置用 `WorkspaceRoots::open(project, active, retained)`，缺失时不会补建。恢复已登记的位置须用 [WorkspaceRoots::reopen](14-registration.md) 核对原登记。第三项为 `&[&Path]`，没有其他目录时传 `&[]`。最多七个保留目录。私有目录之间可以嵌套，同一对象不能重复。任一目录与项目相同、嵌套或不合规，整组拒绝。
2. **核实宿主的句柄。** 调用 `roots.state_dir()?` 取得 `StateLease`。宿主以可信方式打开候选目录，在枚举、读取或写入会话之前用 `lease.confirm(&file)?` 比对并一直使用这个句柄。先关闭宿主句柄再释放租约。租约只提供核对与元数据，不授予插件私有目录访问权。
3. **限权工作。** `roots.project_path()?` 只提供初选规范路径，供受信宿主显示和构造相对清单。只处理文件时调用 `roots.workspace_files(grants)?`。无命令仍按每个授权的写位决定可否编辑。需要检查时，另行授权并调用 `roots.workspace(grants, command)?`。两者返回同一个 [Workspace](01-workspace.md) 类型。不要取出路径再调用独立构造函数，那会丢失受管绑定的撤销和保留根复核。需要 [Discovery](05-discovery.md) 时单独授权并调用 `roots.discovery(tree, extensions)?`。历史计划、命中、文件名、权限位和工作区身份均不能证明当前仍有许可。宿主在显示、准备、记录和发送每一步分别复核许可并调用 `roots.verify()?`。
4. **结束或切换。** 停止受理，保存最终位置复核结果，再调用 `roots.revoke()`。对每个已登记的检查继续用 [finish_check](02-lifetime.md) 核实终态。丢弃未领取的回执会使该绑定永久无法确认成功。关闭会话、宿主句柄、租约、工作区、发现、创建目标和其他副本，协调者消耗最后一个所有者调用 `roots.try_release()`。核实旧位置后再以新配置重新授权。

只有带检查能力的 `roots.workspace(grants, command)` 要求有效的 `Command`，无效命令不会降级为文件模式。尚未选定命令时使用 `roots.workspace_files(grants)`，禁止以占位程序替代授权。独立的 `Workspace::open`、[Workspace::open_files](13-file-access.md) 和 `Discovery::open` 适用于没有产品私有状态的受信使用者，不能用于上述产品装配。仅在启动器过滤路径无法保护嵌入式消费者，按目录名过滤也无法区分同名源码和真实状态。

## 准入和失败

- **位置。** [根对象](../../../src/hosting/workspace/roots.rs) 保留项目和全部私有目录的规范位置与目录句柄。项目沿用[初选祖先别名](03-identity.md)规则。私有目录逐段拒绝符号链接，要求当前用户持有且模式恰为 0700。允许稳定工作目录下的相对路径。输入和解析后的绝对路径最多各 4095 字节，保留非 UTF-8 路径字节。授权文件名仍受原有字符、大小和数量限制。
- **分离。** 除按路径、设备号、inode 和挂载标识核对，还从实际目录逐级向上检查两个方向的包含关系。禁止私有目录位于隔离命令可见的 /usr。拒绝项目与私有根在同设备的不同挂载。创建前核实保留根和最后一个现有父目录，禁止缺失尾段中出现 `..`。允许在同一父目录创建兄弟目录。每一级成功创建后立即复核权限，最终再核实各根。
- **创建失败。** `InitError` 的 `reason` 提供分类，`planned` 为计划创建的缺失尾段分量数，`created` 仅统计成功的 mkdir。未进入创建时两项均为零。按原配置略去重复分隔和点，从末尾 planned 级的起点向前进 created 级，逐级无链接重开并核对身份与模式。遇到不能核实的一级即停止。保留现场，不自动改权限、删除或重试。成功建目录无法证明已写入会话。
- **分类。** 受管根首次位置、权限和链接违规为 Denied，超限为 Limit，创建竞争为 Conflict，系统资源耗尽、配额、只读介质或机制不可用为 Io。绑定后根复核失败立即撤销，机制故障保留 Io，其余为 Conflict。即使目录移回也须新建绑定。旧独立入口保持原路径错误分类，例如过长目录分量在独立入口仍为 Denied，受管根报 Limit。正文错误遵循[读取故障](08-read-fault.md)。会话格式、模型协议和原工作区身份均未加入状态位置，重开不继承批准。

## 撤销、实际效果和清理

[工作区](../../../src/hosting/workspace.rs) 在采样前后复核，受管输入逐段使用 openat2 阻止跨挂载和链接。发现、[新建](07-create.md) 与 [Git](04-git.md) 在进入各自目录前另行复核。Git 元数据仍要求宿主单独授权，并预先排除 .git 内非受信挂载。

[登记](../../../src/hosting/check.rs)、[副本复制和隔离启动](../../../src/hosting/isolation.rs)、[放行](../../../src/hosting/isolation/process.rs)、写入及新建的最终提交与撤销共用准入锁。先取得许可的步骤可能完成，每个后续步骤仍须复核。撤销可重复，锁外通知检查取消，等待同步 I/O 没有硬上限。拒绝或取消不能撤回已发生的效果。替换明确被文件系统拒绝时为 Io，结果不明包括 EIO、EINTR 以及替换后父目录同步失败均为 Unknown。新建发布后无法再核实也为 Unknown。按原意图查证，禁止自动重做。后续失效时，结果不得继续展示或交给模型。

| 回执 | 受信协调者的动作 |
| --- | --- |
| Ok | 只确认本绑定的本地资源和受管检查。外部句柄、其他进程、网络、写入归属和历史数据须另验 |
| Err((Busy, owner)) | 保存退还的所有者，排空占用后按宿主等待预算重查 |
| Err((Unknown, owner)) | 未知优先于占用，保留所有者及待核实记录。处理存储故障后调用 `owner.retry_cleanup()`，即使清理成功，旧检查和释放仍不能改判 |

[副本清理](../../../src/hosting/isolation/cleanup.rs) 沿用两秒报告期限。固定目录句柄前不复制内容。固定失败只非递归尝试删除空目录一次，确认删除报 Io，否则保留未固定记录，须运维核实。固定后删除失败立即通知未知，每隔 100 毫秒复查，失败且期限已过或原对象不再可证时，将残留交还原绑定。活动绑定拒绝清理，仍有其他占用返回 Busy。排空后每次只对能核实原对象的残留重试一次，同名替代物不删除。独立入口仍按原策略后台重试。

宿主负责受信的 Linux 本地挂载、procfs、/usr、临时树、私有树、祖先和配置的稳定性。禁止在操作中并发迁移、导出私有内容、替换临时树或改挂。跨进程登记、崩溃重启后的回收、未登记历史、恶意同身份竞争和外发许可无法靠单进程目录比较解决。无法满足前提时拒绝装配。

## 复验

仅需文件权限时，运行 `cargo run --frozen --example private_state`。示例使用临时项目、活动目录和独立保留目录，初建和重开各打印一次样本长度，均为 5 字节。示例不配置或运行命令，读取失败时也会尝试释放绑定。真实宿主须另行保存未决意图和协调者。[受管文件测试](../../../tests/managed_files.rs)可单独运行 `cargo test --frozen --test managed_files`，验证同名项目切换、保留目录替换、旧计划、撤销、占用与最终释放。示例中的打开只对受信宿主已选定的根有效。重启时须另行核对登记身份，单靠同名路径不足以接管历史。

在支持 statx 挂载标识、openat2、非特权用户命名空间、Git、bubblewrap 与 prlimit 的 Linux x86_64 上运行 `cargo test --frozen --test private_state --test revoke` 和 `cargo test --frozen --lib hosting::workspace::roots:: hosting::isolation::cleanup:: private_binding_revocation`。[目录契约](../../../tests/private_state.rs)、[撤权与回执](../../../tests/revoke.rs)、[故障注入](../../../src/hosting/workspace/roots_tests.rs)和[新建临界点](../../../src/hosting/workspace/create/tests.rs)分别覆盖位置冲突、原始字节、部分创建、旧根替换、检查停止、复制前撤权、删除失败及提交后失效。

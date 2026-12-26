# HOST06 · 在缺席路径新建一个文件

[基准](../../baseline/hosting/create.md) · [公开契约](../../proposals/workspace-create.md) · [评审](../../reviews/hosting/create.md) · [用法](../../../examples/workspace_create.rs) · [契约测试](../../../tests/workspace_create.rs)

在已有 Git 项目为价格计算补一份测试。即使磁盘上没有这个名字，也要先排除用户已删除的文件。若另一位编辑者在批准后抢先创建，必须留下对方的文件。只在已有目录内发布一个新文件，不能按普通全文替换执行。

## 受信宿主调用

运行 `cargo run --frozen -p loushang --example workspace_create`。示例在自清理 Git 仓库内拒绝空测试，改提一份检查价格的测试，模拟新批准，写入后核对原清单和新文件。没有运行新测试或取得产品验收结论。

1. 使用 [Workspace::open](01-workspace.md) 固定规范项目、1–63 个既有输入和命令。另行核准 [Git 元数据](04-git.md)、精确的项目相对路径、目录与占位元数据、祖先中的嵌套仓库标记检查、单次新建和本次发布对象的核对。新建许可与既有读写、查找和命令分开。按原清单保存 GitSnapshot。确认项目为区分大小写的普通完整检出，目录稳定且目标适合交付。忽略文件也可能获准新建并显示 Untracked，产品必须另查交付范围。
2. 用 `hosting::create::Target::open(&root, &workspace, "tests/total.rs", &cancel)` 取得单次目标。根须为已确认的同一规范绝对路径。对照目标和 Git 基准的输入指纹，核实当前原文、用户要求与来源。基准之前的变化不由 Target 检测。名字沿用 W01，另排除任一段等于 target 或 node_modules 的名称（ASCII 大小写不敏感）。目标不得在原清单。目录已存在，项目内不得穿过挂载点、符号链接或嵌套 .git。
3. 用 `target.plan(&workspace, text, &cancel)` 取得待审计划。原文允许空文本，须 UTF-8、无 NUL、至多 256 KiB，与既有输入合计不超过 4 MiB。核对 path、text、fingerprint、version 和 preview。预览显示缺席、0600、字节数、末行、SHA-256 和新增行。反斜线和控制字符已转义，执行使用精确原文。拒绝则丢弃计划，仍获准且基准未变方可另提。先重新检查许可与输入，再按主体、会话、工具、调用、权限代次、原文、目标、版本和展示独立批准，持久记录单次意图。**保留原 Target 与批准的 Plan。** 重开、重算不能恢复旧审批。
4. 调用 `target.execute(&mut workspace, plan, &cancel)`。一次尝试即耗用该目标的提案和发布资格。保留 Created 的 path、version、digest 和 diff，与批准内容及意图一起核实。用 `target.observe(&workspace, &cancel)` 看当前状态，再用原 Workspace 采集 GitSnapshot，与原基准 compare，检查 HEAD、完整索引及逐路径变化。新文件未加入原来的授权、检查输入或写入见证。宿主应作废旧审批，另行授权新清单，并核实新路径的暂存层 Clean、工作树 Untracked、内容摘要和原文。新建后验证命令也须新提案和批准。
5. 操作会阻塞，分配有容量的执行线程，取消后等待结算。每次操作和展示前复核权限，过期或撤销后停止并释放能力。提案、原文、回执与核实结果可能敏感，不得随意记录或外发。

## 失败与核实

错误为 `create::Error`。内部 Git 观察的 Workspace 错误统一提升为外层 Workspace。execute 返回错误后原目标仍可在许可内观察，不能复用它重试。若要再次尝试，先核实此前结局，再重新准入、提案与批准。

| 结果 | 处理 |
| --- | --- |
| Workspace(Busy) | 未领检查优先于取消。先用 [HOST01](02-lifetime.md) 收尾。Busy 也耗用 Target，旧写入见证保留 |
| Workspace(Conflict) | 已被占位、已跟踪、索引前缀冲突、目录或输入变化、锁竞争、跨实例、计划不符或重复使用。合法 Git 观察与原基准不同也归此类。保留实际内容并核对 |
| Git(Changed)、Git(Invalid)、Git(Unsupported) | 读取器发现活跃索引锁或采样不一致、损坏或不支持的格式。HEAD 查到同名目录、链接、子模块或以文件为祖先时也可能 Unsupported。核实仓库与范围，绝不降级为只看磁盘 |
| Workspace(Denied)、Workspace(Limit)、Workspace(Io)、Workspace(Cancelled) | 本次未提交。分别检查范围或路径、资源限制、系统支持与 I/O、协作取消。已有输入的读取错误仍可能由 W01 映为 Denied。缺失 Git 元数据也可能被拒绝 |
| Workspace(Unknown)、意图未结算或回执丢失 | 核对原意图、实际目录、持久化和 Git 各层。可能已经发布，禁止自动重试、认领或删除 |

observe 的 Absent 仅表示检查时缺席。Occupied 包括外部占位、丢失匹配的对象或未确认发布。MatchesCreation 要求同一 Target 已成功，当前目录、文件对象、模式、单链接、长度、变更时间及内容摘要均吻合。只能识别**可观察的变化**。同一对象在首次发布后取样之前被写回相同字节，或时间粒度不足时，不能反推中间历史。即使匹配也不授予删除或撤销权。新会话不能重建这份见证。

## 发布点和资源

- [Target](../../../src/hosting/workspace/create.rs) 持有父目录。打开时两次检查已有输入、目标缺席、目录链及 [Git 基准](../../../src/hosting/workspace/git.rs)。读取器核对 HEAD 路径和索引中的精确名字及双向分段前缀，绑定 Git 目录对象、HEAD 指向与提交、完整索引字节。遵循 HOST03 的仓库格式与每次采样预算，不运行 Git、配置、过滤器或钩子。审批版本包含新建操作、模式、Target 随机身份、原实例、路径、输入指纹、Git 与目录状态、精确字节。多份计划只供比较。
- [目录复核](../../../src/hosting/workspace/create/access.rs) 重走 HOST02 的规范根，之后逐段用 openat2 限制项目内解析。准入至发布前比较目录链对象、模式、变更时间和长度，无关同目录变化也可能被保守拒绝。发布与观察后续只要求目录链仍指向原对象。通过 O_PATH 与 NOFOLLOW 判断占位，任何条目均阻止发布，绝不读取占位者正文。
- [执行](../../../src/hosting/workspace/create/install.rs) 对本实例首次非 Busy 尝试清除旧的普通写入见证。按授权顺序取得全部输入的非阻塞共享锁，在锁住的对象上重新采样。用父目录的 O_TMPFILE 暂存，发布前加排他锁，写入、设置 0600 和同步。经可信 procfs 另开只读句柄保留见证，核实对象一致。再采样检查输入、Git、目录、缺席与取消。在固定父目录用 linkat 一次排他链接，只有源端使用 procfs 链接。EEXIST 冲突，EINTR 和 EIO 保守报 Unknown，不能发布时不回退到可覆盖操作。
- 一旦链接成功，忽略迟到取消，核实权限与对象，执行文件和父目录同步，复核路径、变更标记与摘要。后续不确定一律 Unknown。全套锁保持至结算，部分取得失败、取消和返回时释放，见证通过另一个只读打开描述保留，不延续发布锁。释放 Target 时关闭父目录和见证。匿名文件在发布前退出时随最后句柄关闭消失，发布后退出可能留下未结算文件。
- 每份成功采样的已有输入合计最多 4 MiB。W01 逐文件读完再累加检查，失败采样可能多读一个文件。例如前 16 个文件已读满 4 MiB，原本为空的第 17 个文件增至 256 KiB，可能读到 4.25 MiB 才返回 Limit。单文件读取另有 256 KiB 加 1 字节的探测限制。超限不会交付新计划或发布。Git 每次另按 HOST03 最多计量 16 MiB。打开与执行各两次采样，计划一次。预览会因转义和行前缀变长。执行需最多 63 份输入锁、匿名文件、只读见证以及采样用句柄。宿主另限并发、保留量及输出。取消无法立即打断内核调用。
- 排他保证只针对链接时所持的父目录对象。Git、目录和输入没有联合事务。末次复查后父目录若被挪走，新文件可能落入迁移后的目录，复核发现时返回 Unknown，不清理任一位置。末次复查后也可能发生忽略锁的外部改写或 Git 变化。无法信任目录稳定性时不得授权。仅支持可信本地 Linux x86_64、procfs、openat2、匿名暂存和排他链接，不保证网络文件系统、恶意同身份进程或持续挂载变化。

在满足上述前提并有 Git、util-linux 的环境运行 `cargo test --frozen --test workspace_create` 及 `cargo test --frozen --lib hosting::workspace::create::`。[内部测试](../../../src/hosting/workspace/create/tests.rs) 在最后复查后由另一进程占位，另验父目录移动、跨挂载、锁与取消、进程退出、Busy 和旧写入见证。独立的系统调用故障注入见评审记录。

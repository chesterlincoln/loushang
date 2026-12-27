# Coding · 在不运行命令的情况下分析和修改文件

[任务依据](../../baseline/production/k34-b.md) · [D1–D5 契约](../../proposals/k34-b.md) · [项目入口](07-project.md) · [独立示例](../../../examples/file_task.rs) · [下游测试](../../../tests/coding_files.rs)

## I1　从用户选定的文件开始

用户希望了解为什么金额总是零，尚未指定检查命令。受信宿主按项目登记核对原主体、任务、根和可披露内容，先让用户选择文件。以下片段假设宿主已经拿到登记及这次的许可，完整调用见示例。

```rust
let task = Project::open(&roots, "为什么总额总是零？")?;
let files = task.files(Profile::ReadOnly, &approved, selected)?;
let mut coding = Coding::for_files(files, Registry::new(&[])?)?;
```

使用 `production::coding::Coding` 和 `harness::plugins::Registry`。没有扩展时用空注册表。仅向受信宿主交出 Coding。带检查命令的工作区返回 Hosting 的 Denied，不能降级重试。已约定验收命令并需要先失败再验证的任务仍用[原修复入口](02-coding.md)。新入口也接受其他不带命令的 Workspace，调用方须另证登记来源。

[文件模式](../../../src/production/coding/files.rs)以 Workspace 的已选文件和写位为准，不再传入另一份模式。每个文件可读。只要有一个可写文件，才支持提出整文替换，提案仍限可写目标。只读选集即使来自 Development 也只能读。两种情形均不公布 verify。意图变化不改变文件许可。收窄许可时先结束旧绑定，再重选文件、重建产品。

## I2　绑定与发布

1. 宿主把 `coding.files.v1`、`coding.identity()`、模型和会话标识一起核对，保留独立的根登记和控制代。不能仅凭身份串复活文件、历史、插件或执行权限。示例使用自建私有目录和固定本机身份，`Session::open` 只用于该隔离目录。
2. [Coding](../../../src/production/coding.rs)公布的签名和调用解析共用同一操作上限。内置按 read、可选 write 排列，启用的别名按包 ID 和声明顺序加入。名称不得占用任何内置名，实际操作须受支持。说明和参数模式取自宿主。产品保留完整工具表，受管会话按本轮策略和选择投影。128 项是发布上限，超过即拒绝，裁掉尾部再发布会因整表不匹配而失败。
3. 宿主持有全量声明，在绑定前核对每个工具的实际来源和操作。将等序的完整 Registration 表及 allowed 决定交给 [Managed](../harness/37-managed.md)。先 bind 并单独保管 ExecutionRecovery，再按 status 返回的 selection 执行 publish。默认只请求明确允许的内置工具。禁写要同时拦截每个写别名，用户启用或复位不能扩大上限。允许发布后换表失败会停用，核实状态再重发。不要回退裸 Run。
4. edit 后只用新视图启动。Managed 在发布时冻结提示，模型指令仅说明文件权限上限和操作条件。每次采样以实际工具表决定可用能力，仅留别名或没有工具时也可解释缺口。关闭工具并不会隐藏提示中的文件名，未准披露路径时先收窄选集。正文、差异、用户输入和历史均需按接收者核密，未确认时停止交付。不自动加入项目指令或插件描述。

## I3　写入与结果

[详细审批](../harness/39-approval.md)要求当前模型原参数和完整影响。持久提案只存摘要、调用键、版本和期限等必要信息。版本涵盖产品代次、工具名、工作区计划，受管调用键还包含绑定与视图代次。只读结果不建提案。拒绝无执行结果，批准须先展开核对目标、完整替换文本、差异、权限和后果。明细超限或无法完整呈现即停止，不走旧 approve。终端显示须处理控制字符，实际内容以完整原参数为准。

执行前重新检查版本、文件、权限和取消。允许审批并不保证写入成功。外部先改造成版本变化时，保留他人修改并核对失败结果。不得仅凭模型成功停轮判断写入成功。成功写入以 files.v1 记录。返回和保存的结果可能含敏感差异。必须单独核准这些接收者与留存位置。

[工作投影](../../../src/production/coding/projection.rs)只使用当前方法的执行证据。有效写入后为 Changed，后续文件变化或无法重核时为 Stale。无写入证据时显示 Open。文件模式不接受任何检查事实，也不能成为 Verified。失联时先看治理状态，Open 不证明文件未变。

## I4　撤权与未决结果

整体失权须让 Interaction::verify 拒绝，停止新操作并取消在途工作，等待其结束和资源归还。绑定释放后核对原存储。换代或重开应重新确认用户、登记、许可和模型，重建产品，默认无发布。只有原执行者能从保留的恢复凭据领取责任。已批准却没有结果时，区分从未开始与已发生效果，核实终止和清理再用 reconcile 确认。重复提交同一确认不会重新执行，也不补造丢失的产品差异。查不到原事实或凭据时保持未决。

[故障试验](../../../tests/coding_files/recovery.rs)在排他目录中分别于批准通知撤根、写入后撤回结果记录权限。前者挡住执行，后者原文件已替换。两者都等待原执行者核实。普通仓库不能仅凭看到相同文件内容就认定成功。跨进程凭据、真实授权、长审批、命令、检索、片段读取、启动器、真实模型和四端接入另验。

## I5　独立复验

Linux x86_64、可用的本地文件系统和 procfs、Rust 2024、Clippy、GNU sed、Python 3.11 以上、系统 TLS 开发库及锁定 Cargo 缓存。在仓库根运行 `sh scripts/check-coding-files.sh`。[脚本](../../../scripts/check-coding-files.sh)裁剪 SDK，仅引入 AI、Agent、Foundation、Harness、Hosting 和 Coding。独立下游使用 loushang、async-trait、serde_json、tempfile 与 Tokio 的 rt、macros。需要复用缓存时可设置专属绝对路径 CARGO_TARGET_DIR。

脚本核对主锁子集、格式、Clippy、17 项文件契约及 3 项旧扩展的顺序和容量测试，并实跑示例，检查写满退出、清理及误引 AppHost。另可直接运行 `cargo run --frozen --example file_task`。本机替身收到实际文件后输出两行。合成目录退出后清理。

```text
sum.rs 返回固定值 0。
本地只读分析，未运行检查。
```

在允许非特权用户命名空间的 Linux 上另运行 `cargo test --frozen --test coding baseline_change_recheck_and_reopen -- --exact`，以旧入口实际跑 cmp 复核修复证据和重开。

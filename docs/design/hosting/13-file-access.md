# HOST13 · 先选文件，按需另行配置检查

[文件规则](01-workspace.md) · [工作区身份](03-identity.md) · [查找和回读](05-discovery.md) · [精准编辑](06-edit.md) · [示例](../../../examples/workspace_files.rs) · [契约测试](../../../tests/workspace_files.rs)

## F1　从读取任务开始

项目还没有确定测试入口时，受信宿主可以用 `Workspace::open_files(root, grants)?` 打开指定文件。每个 `Grant` 包含项目相对路径与该文件的 `writable` 位。只看文件时设为 `false`，用 `read(path)?` 取得文本。宿主先确认规范根目录和读取范围，打开时即读取并校验全部输入。必须指定 1 至 64 个不同的已有普通文件，每个最多 256 KiB，合计最多 4 MiB。路径限制、单链接、UTF-8 与无 NUL 要求同 W01。

已选定检查程序时继续使用 `Workspace::open(root, grants, command)?`。两个构造函数返回同一个类型，因而文件、计划、Git 和编辑协议各维护一份。引入平行类型会重复这些协议。用占位程序会凭空增加执行能力。实例没有切换模式的接口。`can_check()` 只回答本次打开是否配置了命令，每次检查仍需另行授权。

## F2　拒绝和重新选择

无命令时 `plan(Operation::Check)` 在采样前返回 `Error::Denied`。即使持有别处生成的有效检查计划，`start_check` 和 `execute` 也不会为它读取正文、创建检查线程或产生待领取的结果。执行入口先检查是否已有未领取结果（Busy），再检查取消（Cancelled）。随后检查操作种类和命令存在性（Denied），才允许重取输入并核对版本（变化时 Conflict）。无命令实例本身没有产生 Busy 的检查来源。若需要验证，先重新核实来源、项目范围、参数、依赖和输入，打开新实例，重新提案并取得本次授权。

## F3　保持已有身份

[准入与身份编码](../../../src/hosting/workspace/access.rs)集中检查两个入口。命令配置必须满足原限制。空参数向量返回 Denied，零时长或超过 60 秒返回 Limit，均不会降为文件模式。身份按原顺序纳入规范路径、设备号与目录 inode、按名称排序的授权和写位、逐项命令参数、16 字节大端纳秒数。无命令时无参数，以零纳秒结尾。有命令时尾值严格为正。若将来允许零时长，必须先重审编码与迁移。

[Workspace](../../../src/hosting/workspace.rs)保留根目录句柄，打开失败或实例释放时由所有权回收。身份和输入指纹可供重开后比对，不能恢复写权或交换计划。每次打开有独立标识，计划版本仍绑定本次标识及原快照。写入预览从同一快照生成并核对差异的前后全文。读取和计划在调用线程同步进行，宿主须限制并发、阻塞时间及保留的提案数量。没有新增持久化格式，不承诺跨机或目录重建后身份稳定。

## F4　从查找到提案

1. 在获准范围调用 `Discovery::inspect`，核对遗漏、路径与命中位置。存在遗漏、重名、未获准的依赖时先说明范围并重新选择。发现许可和模型外发许可分别检查。
2. 对每个选定文件重新确认读写许可。用原发现实例回读候选，对照工作区的当前文本。编辑时还需核对 `edit_source` 的原文与命中位置，按字节生成 `plan_edit`。任一变化都须重新定位。拒绝时丢弃计划，修订后再次展示完整差异。
3. 宿主先保存批准和意图，再消费对应计划。核对写入回执与实际文件。Conflict 时保留他人修改，Unknown 或丢失回执时按原意图核实，禁止盲重试。普通编辑器可能忽略协作锁，最后核对与替换之间仍有竞争窗口。
4. 宿主单独管理新建、Git 元数据、外发与执行能力。所有写位设为假只限制已有授权文件的改写，无法禁止另行申请新建。不可向不受信插件交出裸实例或计划。撤权时阻止新调用、取消并等待在途操作、核实未决意图，再释放实例。

## F5　复验

Linux x86_64、可用的 procfs 和本地普通文件系统。在 Cargo 根目录运行以下命令。示例在私有临时目录模拟本地授权，默认只读，editor 仅显示待批差异。角色变量仅用于合成示例。契约测试另在临时目录模拟批准、执行写入并检查冲突。两者均不运行项目检查程序。

```sh
cargo run --frozen -p loushang --example workspace_files
READER_ROLE=editor cargo run --frozen -p loushang --example workspace_files
cargo test --frozen --test workspace_files
cargo test --frozen --lib hosting::workspace::read_faults::file_only_check_never_samples_a_body_or_starts_an_owner -- --exact
```

[故障注入](../../../src/hosting/workspace/read_faults.rs)用一次性读取错误和启动标记验证三个拒绝入口都未消费探针。真实审批、重启恢复、命令执行和仓库交付需在宿主与产品接入时另验。

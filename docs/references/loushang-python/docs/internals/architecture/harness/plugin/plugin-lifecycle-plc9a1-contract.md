# PLC9A1 · 插件管理操作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a1-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a1-contract.md)（机器辅助翻译）

## 基本原则

1. 命令表示意图；投影报告观察到负责方事实。
2. 理想状态，来源可用性，运行时趋同，清理和备份保留为独立维度，保持独立修改。
3. 一个投影是只读加盟。其记录每捕获负责方修订版本，报告无支持或不明维度，并可能暴露 skew；它从不将一个合成的真理写回负责方。
4. 关联标识属于应用程序 request/result。持久化操作和幂等性标识继续属于管理层命令日志。
5. 后遗症授权导入一次。任何期望状态历史，包括一个 `absent` 墓碑，都是权威永远的，决不能重新播种。
6. 来源 add/remove 变更可用性。Plugin install/enable/disable/remove 变更期望状态。兼容性别名从未越过边界。

## A1-1：与传输无关的应用端口

`src/loushang/harness/plugin_management/application.py` 拥有通用应用程序边界：

- `PluginManagementCommandPort` 接受一个版本的关联请求，并在不解释传输状态的情况下返回持久化操作记录；
- `PluginManagementQueryPort` 接受一个 Product/scope 查询，并返回一个版本的关联投影；
- `PluginManagementCommandApplication` 是 `PluginManagementService` 之上的轻量适配器。后者仍是唯一有权处理期望状态命令的组件。与
- `PluginManagementReadModelProjector` 捕捉期望的状态，操作，赋能的迁移，来源，实例，软件包和停用快照并加入它们而不坚持新的时钟。

投影保持命令状态与趋同分离。它报告选定的不可变软件包和实例修订版本，操作摘要，实例状态，retirement/cleanup 证据，负责方修订版本，不支持或未知的维度以及明确的 skew 分类。缺少的可选负责方端口仍然可见为不支持；缺少来自支持的负责方的事实未知或 skew 且从未被发明。

来源投影是故意惰性的。`manifest_enabled_default` 是输入到一次性的 A1-2 迁移。`availability` 报告来源决定权可达性，不能启用或禁用一个安装。

## A1-2：旧版启用设置的单向迁移

A1-2 用命令的状态执行一个持久化 Product/scope/Installation 迁移日志：

```text
accepted -> desired_committed -> compatibility_window -> finalized
```

回执绑定了迁移 schema/epoch，安装键，准确的软件包修订版本，遗留的输入指纹，事先希望的状态存货修订版本，承诺的状态转换或 `already_authoritative` 处置以及日志修订版本。在一个迁移锁下：

- 永不见的安装可一次从明显的残废的状态和清单安装的默认中引种；
- (a) 任何原有的预期历史均得胜而不发生变更；
- `desired_committed` 重放相同的确定性操作之前的崩溃；
- (a) 观察到确切的状态转换并推进回执而不是发布新的意图后坠毁；与
- 运行时，不支持选择或变更前观测到的较新迁移 oc 失败时拒绝操作。

`compatibility_window` 期间，遗留的球场是规范理想状态中衍生出的降级投影。Current 写入方拒绝独立旧版 Plugin 允许变更，一旦一个回执存在。最终确定需要记录最小的运行时，backup/restore 和滚向前的证据加上一个明确绑定的决定权，在日志附加 `finalized` 之前验证准确的迁移和证据。没有决定权，第一次定稿被拒绝；在已经敲定的回执中，回放仍为幂等的。Coding 尚未绑定一个产值 backup/restore 决定权，所以 PLC9E 最终确定或删除遗留字段并不是证据。重新开放时，Coding 的运行时和只读管理入口除了迁移时代外，还使用 PEP 440 版本订单将安装的运行时版本与最终确定的最小值进行比较。缺少或超过版本的，在管理层恢复或 Product 选择之前被拒绝。

兼容性层是最小的隔离标记感知运行时，不是每个二进制文件都早于 PLC9A1。回执一旦存在，直接降级到前隔离标记二进制文件是不支持的，因为二进制文件可以重现对等的状态。恢复从这种降级需要离线恢复，然后滚动；证据记录的定稿明确了边界的运作。

通用的实现位于 `src/loushang/harness/plugin_management/enablement_migration.py` 中。Coding 在已有的工作区私有 Plugin 状态根目录下将其绑定为 `enablement-migration.jsonl`，并在恢复管理操作. 之前检查所支持的时代。软件包数据或 Session 日志下没有迁移日志存储。

Coding 基，能力和连续性装配导入它们的准确的遗留选择输入在升起前。已经看到的理想历史被收录为 `already_authoritative`，再也没有 Product 默认重新启用。一个永不见的残疾安装发布到精确的不可变修订版本，种子残疾，并留置未挂载。

`src/loushang/harness/package_product/_coding_plugin_enablement.py::CodingPluginEnablementCompatibilityWriter` 将部署的 Coding 投影绑定在现有的 Plugin 管理抓取和配置注册表上。在 POSIX 上，抓取负责方将现有的私有工作区根目录钉上无跟随目录句柄。在 Windows 上，它通过工作区根目录从私有状态基部验证每个目录组件，然后用 `CreateFileW`，`FILE_LIST_DIRECTORY`，`FILE_FLAG_OPEN_REPARSE_POINT` 和 `FILE_FLAG_BACKUP_SEMANTICS` 打开根目录。打开的描述符必须与被俘的根目录标识匹配。每一个 coordination/owner 锁和日志然后通过 `NtCreateFile` 以它的单元名称打开，其中描述符为 `OBJECT_ATTRIBUTES.RootDirectory`；加锁与读取永不重解绝对工作区路径。因此，根目录或祖先 rename/replace 不能将一个捕获重定向到另一个树上，同时重排子项失败时拒绝操作。一个缺席的工作区根目录是空的兼容性来源：核对不创建根目录或锁文件。其他平台在读状态前没有两个能力失败时拒绝操作。在钉住的根目录下，读取器取常见的协调锁，迁移事务锁，期望的日志锁和迁移日志锁，按固定顺序排列。因此，它不能观察到写入方的部分附着物，也不能将一个迁移事务期望状态与另一个回执结合。生投影是只读：不完全的崩溃尾巴不是被承诺的记录，即使它是在战术上有效的 JSON；终止的新线是附件提交标记。尾巴被忽略直到规范负责方修复，而一个畸形的完整记录仍然致命。然后写入方在发送一个有类型的投影到设置负责方之前，释放每个工作区锁。过期捕获器无法替换每工作区投影更新的。私有的根目录契约排除了已经用相同的 OS 主体和决定权运行的代码，以直接替换日志条目；这样的代码需要单独的 Process/Sandbox 边界，并且从不被承认为兼容性读取器输入。`LayeredConfig.transaction` 键进程 - reentrant 和跨进程锁由每个正态的路径后置层，按稳定顺序进行，并严格重装每个参与的层；架构和容忍重载使用相同的字母改为锁。不受约束的引擎可以直接使用，但 `ScopedConfigRuntime` 声明独有的变种和约束时的投影职责归属。决定权在最后的引擎锁定的 mutation/transaction 关键区段中再次被检查，直接的 `publish()` 也被围起来，因此并发绑定不能留下未预测的提交。因此，每个运行时变更都遵循单一的 `path -> engine -> runtime` 顺序。引擎提交快照在解锁前被捕获并排队，而运行时事务发布一个最终 `ConfigChange`；明确事务中的变换调用返回其结果处理方式，而不是临时收据。双监听器家族运行仅在变更锁后释放。被最终运行时决定权检查拒绝的嵌入式引擎事务从不进入，减速或发布活动外置事务。兼容性事务只保存了未移位的旧版代号，清除了过期会话的旧版叠加，发布了项目降级视图，并验证了有效的迁移值。它的不透明对象能力不能通过重复一个调用方选择字符串来恢复。共享设置负责方完全接受一个 Coding 配置注册表决定权。A173 将完成注册表及其缓存绑定的位置置于配置 Agent `_legacy_compatibility.py::LegacyPluginCompatibilityRegistry` 中。Coding 亚类仅提供写入方建造，布局标识和现有的领域保护机制；隔离标记准入和错误配置仍为 Coding。注册表每工作区保留一个写入方和最新的投影，将汇总发布内容序列化，而不将它的锁保存在配置 I/O 之间，工会保守地禁用 IDs，在任何对等变更前，调用每工作区保护机制。每个发布都有自己的完成和 `BaseException` 回执：其他调用方等待他们的请求，排水机通过失败的请求继续运行，投影没有在失败上回滚。此契约与配置监听器通知队列不同；后者没有替换或给予新的模式。设置通知推迟至核对离开注册表；任意同步发布方自返回不是一个支持的成功路径。Coding 启动，每连续性启动路径(包括空的来源和幂等的提前返回)，CLI 绑定调和；早期的核对失败使用相同的稳定 `CodingContinuityBootstrapError`，可重试性，失败状态投影使用完整的初始化路径。重复使用已经健康过的连续性装配的指纹重试，在瞬变兼容性失败后，会重现其最后的现成状态。具有非隔离标记设置负责方失败时拒绝操作的现有回执。规范提交从持久化回执和想要的日志修复后发生崩溃或写入失败。命令与 `plugin_enablement_compatibility_publish_failed` 仍然明显失败；它从不卷回规范状态或者报告运行时的趋同。

## A1-3: Coding CLI 适配器

A1-3 路由 `--list-plugins`，`--enable-plugin`和 `--disable-plugin` 通过常见的 query/command 端口。格式化和退出代码映射仍为纯 CLI 适配器。它们不能导入或构建持久化分类账，推断成功来自设置或变更来源配置。

`--add-plugin-source`/`--remove-plugin-source` 及其现有的 `--add-plugin`/`--remove-plugin` 别名保留了来源 add/remove 语义。Skill 设置和软件包命令保留其现有的负责方。CLI 期望状态命令对抗一个未安装或未移动的安装失败时有一个稳定可见的诊断码而不是实现一个软件包或改变遗留的设置对等点。`accepted` 或 `desired_committed` 中的回执报告为迁移在建，不是命令准入。

Coding 的 CLI Product 绑定解决了相对本地的来源对工作区，而不是启动器进程目录。在一个规范 enable/disable 命令之后，它公布兼容性窗口的 `disabled_plugins` 值作为衍生的降级视图，同时保留尚未收到迁移回执的遗留的 ID。那笔笔记从来不用来推断命令的成功。来源专用行报告未知的启用，而不是禁用。列出清单还揭示了期望的状态、趋同和迁移阶段；命令输出只说希望的状态承诺，从未声明运行时的趋同。

## 失败与回放语义

- 查询捕获是设计跨越负责方的非事务。负责方修订版本和 Skew 使观测结果边界明确。
- 渴望的 snapshot/history 捕获和每个完整的迁移事务都是各自负责方锁范围内的原子。因此，同时期的回放记录了一种准确的迁移结果。
- 命令重试使用调用方的 operation/idempotency 标识；关联标识当一个操作方恢复相同的操作时，可以变更。
- 终端命令结果不主张运行时趋同。
- 没有实例负责方，运行时的趋同是 `unknown`；空支持的实例快照可能建立不活动观测结果。
- 一个 `absent` 墓碑在重启时仍为权威：一个仍然配置的可变来源既不复检也不复刊。
- 不支持的备份，私有数据或 Worker 维度仍然如此命名。
- 迁移或 CLI 处理都无法执行 Plugin 代码，获取远程交付物，删除数据或削弱 retirement/cleanup 证据。

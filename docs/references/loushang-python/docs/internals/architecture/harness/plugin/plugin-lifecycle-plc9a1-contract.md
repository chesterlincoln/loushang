# PLC9A1 · 插件管理操作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a1-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a1-contract.md)（机器辅助翻译）

## 基本原则

1. 命令表达操作意图，投影报告从各负责方观测到的事实。
2. 期望状态、来源可用性、运行时是否已达到期望状态、清理情况和备份保留情况相互独立，分别维护修订版本。
3. 投影只读地关联各方数据，记录所采集的每个负责方的修订版本，报告不受支持或未知的维度，并可显示各方的版本差异。不得将拼合出的状态回写给任何负责方。
4. 关联标识属于应用请求及其结果。持久化操作标识和幂等标识仍由管理命令日志负责。
5. 旧版启用状态只导入一次。只要存在期望状态历史，即使只有 `absent` 删除标记，也必须始终以该历史为准，绝不能重新初始化。
6. 添加或移除来源只改变可用性。安装、启用、禁用或移除 Plugin 改变期望状态。兼容别名不得混淆两类操作。

## A1-1：与传输无关的应用端口

`src/loushang/harness/plugin_management/application.py` 拥有通用应用程序边界：

- `PluginManagementCommandPort` 接受一个版本的关联请求，并在不解释传输状态的情况下返回持久化操作记录；
- `PluginManagementQueryPort` 接受一个 Product/scope 查询，并返回一个版本的关联投影；
- `PluginManagementCommandApplication` 是 `PluginManagementService` 之上的轻量适配器。后者仍是唯一有权处理期望状态命令的组件。
- `PluginManagementReadModelProjector` 捕捉期望的状态，操作，赋能的迁移，来源，实例，软件包和停用快照并加入它们而不坚持新的时钟。

投影保持命令状态与趋同分离。它报告选定的不可变软件包和实例修订版本，操作摘要，实例状态，retirement/cleanup 证据，负责方修订版本，不支持或未知的维度以及明确的 skew 分类。缺少的可选负责方端口仍然可见为不支持；缺少来自支持的负责方的事实未知或 skew 且从未被发明。

来源投影本身不会执行变更。`manifest_enabled_default` 仅作为 A1-2 一次性迁移的输入。`availability` 只报告权威来源能否访问，不能启用或禁用安装实例。

## A1-2：旧版启用设置的单向迁移

A1-2 用命令的状态执行一个持久化 Product/scope/Installation 迁移日志：

```text
accepted -> desired_committed -> compatibility_window -> finalized
```

回执绑定了迁移 schema/epoch，安装键，准确的软件包修订版本，遗留的输入指纹，事先希望的状态存货修订版本，提交的状态转换或 `already_authoritative` 处置以及日志修订版本。在一个迁移锁下：

- 永不见的安装可一次从明显的残废的状态和清单安装的默认中引种；
- (a) 任何原有的预期历史均得胜而不发生变更；
- `desired_committed` 重放相同的确定性操作之前的崩溃；
- (a) 观察到确切的状态转换并推进回执而不是发布新的意图后坠毁；
- 运行时，不支持选择或变更前观测到的较新迁移 oc 失败时拒绝操作。

在 `compatibility_window` 期间，旧字段由规范的期望状态推导而来，供降级时使用。一旦已有回执，当前写入方就拒绝单独修改旧版 Plugin 启用状态。最终确认前，必须记录最低运行时版本、备份与恢复以及向前迁移的证据。还须显式绑定授权方，由它核验本次迁移及对应证据，之后日志才能追加 `finalized`。缺少该授权方时拒绝首次确认，重放已确认且精确匹配的回执仍然幂等。Coding 尚未绑定生产环境的备份与恢复授权方，因此不能据此认定 PLC9E 已支持最终确认或删除旧字段。重新打开时，Coding 运行时和只读管理入口除检查迁移纪元外，还须按 PEP 440 的版本排序规则比对已安装的运行时版本与最终确认的最低版本。若版本缺失或过低，须在管理恢复或 Product 选择之前拒绝操作。

兼容性层是最小的隔离标记感知运行时，不是每个二进制文件都早于 PLC9A1。回执一旦存在，直接降级到前隔离标记二进制文件是不支持的，因为二进制文件可以重现对等的状态。恢复从这种降级需要离线恢复，然后滚动；证据记录的定稿明确了边界的运作。

通用的实现位于 `src/loushang/harness/plugin_management/enablement_migration.py` 中。Coding 在已有的工作区私有 Plugin 状态根目录下将其绑定为 `enablement-migration.jsonl`，并在恢复管理操作. 之前检查所支持的时代。软件包数据或 Session 日志下没有迁移日志存储。

Coding 的基础、能力和会话延续组件在挂载前分别导入原有的选择输入。若已有期望状态历史，则以 `already_authoritative` 记录回执，Product 默认值绝不能使其重新启用。对首次出现且已禁用的安装项，发布其精确的不可变修订版，将初始状态设为禁用，并保持未挂载。

`src/loushang/harness/package_product/_coding_plugin_enablement.py::CodingPluginEnablementCompatibilityWriter` 将已部署的 Coding 投影绑定到现有插件管理采集机制和 Config 注册表。在 POSIX 上，采集组件通过不跟随符号链接的目录句柄固定现有私有工作区根目录。在 Windows 上，它逐级校验从私有状态基目录到工作区根目录的所有目录，再使用 `CreateFileW`、`FILE_LIST_DIRECTORY`、`FILE_FLAG_OPEN_REPARSE_POINT` 和 `FILE_FLAG_BACKUP_SEMANTICS` 打开根目录。所获描述符的身份必须与采集到的根目录身份一致。随后，所有协调锁、负责方的锁和日志都通过 `NtCreateFile` 以单段名称打开，并使用该描述符作为 `OBJECT_ATTRIBUTES.RootDirectory`。加锁和读取时均不重新解析工作区绝对路径。因此，重命名或替换根目录及其祖先目录无法将本次采集重定向到另一棵目录树。遇到重解析点子项时拒绝访问。工作区根目录不存在时，兼容数据源视为空，核对过程不创建根目录或锁文件。若其他平台两种能力均不具备，则在读取状态前拒绝操作。固定根目录后，读取方按公共协调锁、迁移事务锁、期望状态日志锁、迁移日志锁的固定顺序加锁，避免读到写入方只追加了一部分的数据，或把一次迁移的期望状态与另一次迁移的回执混用。原始投影只读。崩溃留下的不完整尾部即使符合 JSON 语法，也不算已提交记录，行末换行符才是追加提交的标记。在原负责方修复前忽略该尾部，格式错误的完整记录仍属致命错误。写入方释放所有工作区锁后，才向设置管理方发送类型化投影。旧的采集结果不得覆盖同一工作区较新的投影。若代码已使用相同 OS 主体运行，且有权直接替换日志条目，则超出私有根目录契约的保护范围。这类代码需要单独的进程或沙箱边界，绝不能作为兼容读取器输入。`LayeredConfig.transaction` 对每个有路径支持的配置层按规范化路径建立进程内可重入锁和跨进程锁，以稳定顺序获取这些锁，并严格重新加载所有参与层。构造和容错重载使用相同的读锁。未绑定的引擎可以直接使用。绑定后，`ScopedConfigRuntime` 独占变更和投影权限。在最终持有引擎锁的变更或事务临界区内再次检查权限，直接调用 `publish()` 也受限，避免并发绑定留下未经投影的提交。所有运行时变更都遵守 `path -> engine -> runtime` 的唯一次序。释放锁前捕获引擎提交快照并入队。运行时事务只发布一份最终的 `ConfigChange`，显式事务内的变更调用返回该事务的结果句柄，不返回临时回执。两类监听器都只在释放变更锁之后运行。如果最终运行时权限检查拒绝嵌套引擎事务，该事务既不会进入活动的外层事务，也不会递减其计数或发布其结果。兼容事务只保留未迁移的旧版 ID，清除过期的会话级旧版覆盖设置，发布项目降级视图，并核实已迁移的生效值。调用方不能通过重复某个自选字符串重新取得不透明的对象能力。共享设置管理方只接受一个 Coding 配置注册表作为权威来源。A173 把完整的注册表及缓存绑定放在 Config 的 `_legacy_compatibility.py::LegacyPluginCompatibilityRegistry` 中。Coding 子类只提供写入器构造、布局标识和既有领域守卫。缺少隔离标记时的准入规则及错误定义仍归 Coding。注册表对每个工作区只保留一个写入器和最新投影。汇总发布串行执行，配置 I/O 期间不持有注册表锁。禁用 ID 保守地取并集，修改任一相关方前先调用每个工作区的守卫。每次发布都有自己的完成通知和 `BaseException` 回执。其他调用方等待自己的请求。处理队列时遇到失败仍继续后续请求，失败不回滚投影。此契约与 Config 监听通知队列不同，不替换原队列，也不给原队列增加模式。核对流程离开注册表后才发送设置通知。不支持任意发布方同步重入自身。Coding 启动、所有 Continuity 启动路径（包括来源为空或幂等而提前返回的路径）和 CLI 绑定都执行核对。提前核对失败时，沿用完整启动流程的稳定 `CodingContinuityBootstrapError`、可重试性及失败状态投影。若相同指纹的重试复用健康的 Continuity 装配，则在暂时性兼容失败后重新发布最后的就绪状态。已有回执但设置管理方不支持隔离标记时拒绝操作。规范状态提交后若崩溃或写入失败，从持久化回执和期望状态日志修复。命令仍明确返回 `plugin_enablement_compatibility_publish_failed`，不回滚规范状态，也不报告运行时已达到期望状态。

## A1-3: Coding CLI 适配器

A1-3 路由 `--list-plugins`，`--enable-plugin`和 `--disable-plugin` 通过常见的 query/command 端口。格式化和退出代码映射仍为纯 CLI 适配器。它们不能导入或构建持久化分类账，推断成功来自设置或变更来源配置。

`--add-plugin-source`/`--remove-plugin-source` 及其现有的 `--add-plugin`/`--remove-plugin` 别名保留了来源 add/remove 语义。Skill 设置和软件包命令保留其现有的负责方。CLI 期望状态命令对抗一个未安装或未移动的安装失败时有一个稳定可见的诊断码而不是实现一个软件包或改变遗留的设置对等点。`accepted` 或 `desired_committed` 中的回执报告为迁移在建，不是命令准入。

Coding 的 CLI Product 绑定解决了相对本地的来源对工作区，而不是启动器进程目录。在一个规范 enable/disable 命令之后，它公布兼容性窗口的 `disabled_plugins` 值作为衍生的降级视图，同时保留尚未收到迁移回执的遗留的 ID。那笔笔记从不用来推断命令的成功。来源专用行报告未知的启用，而不是禁用。列出清单还揭示了期望的状态、趋同和迁移阶段；命令输出只说希望的状态提交，从未声明运行时的趋同。

## 失败与回放语义

- 查询捕获是设计跨越负责方的非事务。负责方修订版本和 Skew 使观测结果边界明确。
- 渴望的 snapshot/history 捕获和每个完整的迁移事务都是各自负责方锁范围内的原子。因此，同时期的回放记录了一种准确的迁移结果。
- 命令重试使用调用方的 operation/idempotency 标识；关联标识当一个操作方恢复相同的操作时，可以变更。
- 终端命令结果不主张运行时趋同。
- 没有实例负责方，运行时的趋同是 `unknown`；空支持的实例快照可能建立不活动观测结果。
- 一个 `absent` 墓碑在重启时仍为权威：一个仍然配置的可变来源既不复检也不复刊。
- 不支持的备份，私有数据或 Worker 维度仍然如此命名。
- 迁移或 CLI 处理都无法执行 Plugin 代码，获取远程交付物，删除数据或削弱 retirement/cleanup 证据。

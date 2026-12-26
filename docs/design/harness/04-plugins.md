# PL01-R2a · 预检本地插件

[上游与工作差距](../../baseline/plugins/manifest.md) · [公开契约及 v1 字段表](../../proposals/plugin-manifest.md) · [评审与实测](../../reviews/plugins/manifest.md) · [旧版启停](../production/01-capabilities.md)

维护者可在现有会话继续工作的同时，预览下一组本地声明，定位缺失依赖或同名工具。这里交付到包级静态检查。实际启用需要产品准入、会话授权和运行治理。工具别名只能请求宿主已有的操作。

## 从发现到改选

执行 `cargo run --frozen -p loushang --example plugin_discovery`。[示例](../../../examples/plugin_discovery.rs)在临时目录创建一份依赖内置书目包的声明，先列出 `notes.json`，选中后才读内容。按 `base`、`notes` 顺序列出来源、格式、修订、所需操作和依赖，活动工具数仍为零。

1. 按用户明示的专用目录调用 `Directory::open`，遍历 `names()`。仅支持 Linux x86_64，要求 openat2 和正常挂载的 procfs。根须为受信的普通本地文件系统。宿主核对目录权限，禁止从模型或清单接受路径。最多 256 个直接子项，含无关文件，不计 `.` 和 `..`。候选为小写后缀 `.json`，前缀限 1 至 64 个 ASCII 字母、数字、下划线或连字符。非法候选名、重复目录项或枚举失败时，修正目录后重新发现。
2. 对选中的单名调用 `directory.inspect(name)`，内置声明用 `Candidate::builtin(label, bytes)`。调用方保留目录标识到用户已选路径的对应关系，向有权查看者显示可识别的来源。不要将目录和正文写入日志。核对 `format_version()`、`source()`、`revision()`、`dependencies()` 和 `contributions()`。说明文字须作为不可信文本处理。
3. 显式传入完整目标组，含保留项和全部依赖。使用现有会话的 `Registry::preview`，独立作者可用 `Registry::new(&["read"])` 声明宿主支持的操作。候选不从活动表补依赖。要预览替换，只选新修订。返回的借用顺序仅供核查，不能凭它发布或取用句柄。

执行 `cargo run --frozen -p loushang --example plugin_conflict`。[示例](../../../examples/plugin_conflict.rs)用两个候选的下标指出 `books` 和 `notes` 都提供 `lookup`。用户明确只留书目包后重新预检。所有下标从零起，按传入顺序和原声明顺序定位。

| 错误 | 如何恢复 |
| --- | --- |
| `Missing(i, j)` | 核对 `selected[i].dependencies()[j]`。检查对应来源与修订后显式补入依赖，重传整组。 |
| `Cycle(path)` | 顺着下标逐边查看依赖，末点重复首点。修改依赖或移除成环的包，并检查剩余依赖是否齐备。 |
| `NameConflict((i,j),(k,l))`、`ReservedName(i,j)`、`UnknownOperation(i,j)` | 用 `selected[i].contributions()[j]` 及冲突方同样的位置核对提供者、名称和请求的操作。改选或修订声明。 |
| `DuplicateId(i,k)`、`DuplicateSource(i,k)` | 比较两个包的来源与修订，只保留明确选中的版本。 |
| 文件变化、I/O 或格式错误 | 显示分类。重新检查实际原件，按需刷新目录。系统能力缺失则停止，不能改用不受限的路径打开。 |

## 内部边界

- [目录](../../../src/harness/plugins/manifest/directory.rs)持有打开的根描述符。枚举用原始文件名字节排序和去重，再过滤候选。子项在根下以 O_PATH 固定，拒绝跨挂载及链接，先查普通文件、唯一链接和长度，再经 procfs 重开固定对象。最多读 65,537 字节，核对设备、inode、链接数、长度、mtime 和 ctime。只保证受检内容冻结，不能探测所有并发写入或提供多文件原子快照。同步 I/O 由调用方安排，取消后丢弃结果。目录析构关闭描述符。
- [候选](../../../src/harness/plugins/manifest/mod.rs)先用 [F01](../foundation/01-json.md) 对原件执行 65,536 字节、4 层、160 值上限和重复键检查，限定具名对象和整数格式版 1。再将同一原件解到拒绝未知字段的 v1 结构体，与[原安装入口](../../../src/harness/plugins.rs)共用字段校验和修订摘要。保留原件和解析值。目录标识不证明信任，Revision 不含来源。位置数组曾被旧 install 接受。自 [PL02](../plugins/02-assembly.md) 起，两入口均拒绝，旧入口返回 Invalid，候选检查返回 Schema。无跨语言互读承诺。
- [静态预检](../../../src/harness/plugins/manifest/preview.rs)借用 Registry 的已发布操作。依次核查唯一来源、ID、操作和工具名称，再核实依赖存在。最多 64 包，每包 16 个依赖和 32 个贡献。每步按 ID 从未排定集合找最小就绪项，最坏扫描包数的平方次，每次检查至多 16 个有序映射查询。无就绪项时沿剩余依赖边行走至首个重复点，舍去环外前缀。返回的次序只表示包依赖，实例绑定和产品兼容性另验。

PL01-R2b/c 仍须让新旧装配路径统一准入，消费受检快照并重核会话、来源、代次、策略及依赖闭包。更新失败保留旧装配，重新授权和原子发布需另验。产品分别验证多族贡献、签名和完整工具集预算。当前示例未验证事务装配或终端使用。

## 复验

运行 `cargo test --frozen --lib harness::plugins::manifest` 及 `cargo test --frozen --test plugins --test plugin_manifest --test plugin_manifest_edges`。[契约](../../../tests/plugin_manifest.rs)验证文件及活动会话边界，[补充测试](../../../tests/plugin_manifest_edges.rs)覆盖多字节长度、非零下标和四包全部 4,096 种无自环有向图。对每个图枚举 24 种顺序核对最小可用次序，无法排序时核查实际环的每条边。

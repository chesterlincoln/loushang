# K04 · 预检完整能力组合

[需求和上游依据](../../baseline/plugins/k04.md) · [完整契约 D1–D4](../../proposals/k04.md) · [评审记录](../../reviews/system/launch.md) · [实现](../../../src/harness/plugins/composition.rs)

阅读室维护者要把内置索引和本地书目一起选入查询槽。只选书目时，预检指出书目缺少第一项依赖。补齐索引并重新核对后，索引先就绪，查询槽按能力名先列书目。整个过程不会安装、加载、授权或发布。

## 在干净工程验证

在 Linux x86_64 仓库根运行 `sh scripts/check-plugin-composition.sh`。需要 Rust 2024、Clippy、rustfmt、已缓存的 Cargo 依赖、可执行且空间充足的临时目录和 /dev/full。可用 TMPDIR 指定可信的私有临时目录。[脚本](../../../scripts/check-plugin-composition.sh)只取 Foundation、插件模块、锁和书目原件，隔离 SDK 仅依赖 serde、serde_json、sha2、rustix 和 uuid。下游只依赖该 SDK。

[示例](../../../examples/plugin_composition.rs)也可单独运行 `cargo run --frozen -p loushang --example plugin_composition`。应依次看到缺索引的提示、index v1、review v2、queries books.lookup、queries library.index 及未加载未授权的说明。脚本另核[契约](../../../tests/plugin_composition.rs)、输出写满失败、格式和静态检查，末尾故意误引 production，需看到 E0432 且脚本退出 0。退出时清理本次临时目录。

## I1　宿主接入

1. 在同一个产品、工作区、主体和策略下，先核读取权与具体来源，用 [K01](08-verify.md) 的 verify 核独立保管的 Pin。每个 Pick 借用一件 Artifact，填写宿主核实的来源类别 Origin 与整包配置层 Layer。保留真实来源和原输入顺序，不接受包自报的作用域、路径或授权。
2. 产品独立列出所有可开放的 Slot 和精确 Permit。不可从来件生成核准表，不能开放授权、审批和沙箱等核心环节。列全依赖和每包全部能力。独占改选须先移出旧候选再重核整组。聚合不排执行先后，有序必须逐项给 rank。
3. 调用 `loushang::harness::plugins::composition::resolve(&picks, &slots)`。成功时从 packages 查就绪次序，从 bindings 按槽回查预期。两者都借用原输入。Preview 可以自行构造，不得作为权限或发布凭据。禁止把含正文的原件交给插件。
4. 失败时按 [D3](../../proposals/k04.md) 的零基下标回查同一输入。例如 Missing(Site(0, 0)) 指首包首项依赖。保留旧组合，修正后重新核准整组再验。调用前可停止，返回后可丢弃视图，输入由宿主释放。重启、换配置、策略变化或撤销后重新核对。

## I2　实现与限制

- 复用 K01 的普通名检查和插件组的 64 包上限。K01 已限制每件至 65,536 字节和最多 32 项声明，原件合计至多 4 MiB。先验最多 64 槽并逐槽扣除 2048 项总预算，再建索引。宿主另限输入构造、解析值和并发。
- 以完整能力名和 ABI 连边，区分声明版本与包发布号。按包 ID 字节序逐根、依赖原序深搜。就绪表去重，当前路径截取真实闭环。至多 64 个包，线性查询这两张短表即可。按包名匹配会误报 library.index 缺失，按发现顺序排队会改变结果。
- 按包 ID 和能力 ID 建预期位置表，逐能力取出唯一位置并核对修订、ABI、来源和配置层。独占另记首项，剩余预期取最早原位置。出现冲突即拒绝整组，不选择赢家。最后独立排序贡献，不改变依赖顺序。所有索引均为单次调用私有，无持久状态或后台任务。
- [原工具注册表](02-assembly.md)继续管理旧声明的发布和授权。两条入口不互转，不回退。仅支持 K01 v1 的整包能力选择，纯资源另走 K10。未承诺 Python 配置或历史格式互通。变更 ABI、限额、来源、排位、作用域或部分启用须重新核对直接调用方。K05–08、U14 和 J25 仍需验证实际挂载、发布、撤销、执行和可见诊断。

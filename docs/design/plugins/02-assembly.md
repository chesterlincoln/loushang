# PL02 · 原子更新会话中的声明工具

[工作依据](../../baseline/plugins/assembly.md) · [公开契约](../../proposals/plugin-assembly.md) · [评审与验证](../../reviews/plugins/assembly.md) · [发现和预检](../harness/04-plugins.md)

阅读室要给原有查询工具增加按作者检索。管理员先查看影响，核准整组来源和操作，再请产品检查工具总预算。若超额，原来的读者仍能使用按标题检索。管理员修正额度后重新准备计划并授权。发布成功后，新调用只能使用新一代句柄。

## 运行和迁移

在 Linux x86_64 工程根目录运行以下两个示例。使用本地目录需要 openat2 与正常的 procfs。

- `cargo run --frozen -p loushang --example plugin_assembly` 运行[阅读室](../../../examples/plugin_assembly.rs)。先记录由管理员指定的目录和文件来源，再独立选取本次声明。宿主以事先核准的两个文件摘要和明确允许的 read 操作签发许可。调用 find 能查到公开笔记，同一工具查询内部笔记会被拒绝。
- `cargo run --frozen -p loushang --example plugin_reload` 运行[升级和卸载](../../../examples/plugin_reload.rs)。核对旧、新修订及工具名称，在超额时验证旧查询，重新授权发布后检查旧句柄，再卸载整组。

通过 `loushang::harness::plugins::Registry` 管理单一会话。由受信宿主独占 Registry、Plan 和 Grant。仅向有权查看的用户呈现必要字段，禁止把来源调试输出、正文、路径或审批内容直接写日志。

首次成功调用 publish 会替换**全部**注册，包括尚未启用的安装项。此后即使全部卸载，install、install_file、enable、disable、remove 也一律返回 `plugins::Error::Denied`。新产品可以先准备并发布空组，再交给会话。旧产品要一起迁移所有写入口，不能在失败时自建表重走单项路径。

未切换的[旧注册](../production/01-capabilities.md)仍支持合法 v1 对象及单项启停。内容检查统一使用具名字段，先前可意外通过的位置数组会返回 Invalid。将其改为[正式 v1 格式](../../proposals/plugin-manifest.md)，重新核对原始字节摘要。旧表无来源证明，不能从旧 Revision 自动签发许可。PL01 的数组差异记录只描述 PL02 以前的行为。

## 一次完整请求

1. 传入全部目标包，包括保留项及依赖。先借用 `registry.preview(&selected)` 便于按下标定位错误。然后 `registry.prepare(selected)` 取得候选所有权，失败时原候选也会释放。不可根据之后重读的文件解释先前的错误。
2. 按 `plan.replaced()` 核实所有旧 ID、摘要和启用状态，按 `plan.selected()` 查看新包的来源、修订、依赖及贡献。已整组发布时 `registry.composition()` 可借阅当前来源与修订。它不能复制当前快照。若保留项原件已删除，可保持旧组、恢复并复核所需原件、另选完整可用组合或经批准卸载全部。需要立即撤权时先由执行者停止准入。
3. 每个获准包调用一次 `plan.grant(source, revision, operations)`。传入管理者独立核准的来源、修订及所需操作的精确集合，多个别名对应同一操作时只列一次。宿主必须核对审批主体及回答对应的原计划，不能照抄候选的请求自行批准。即使保留的内容没变，提交新计划也要重新授权。
4. 用 `registry.publish(plan, grants, check)` 同步提交。**宿主须从调用前到函数返回一直与写者及策略变化串行化。** 单在回调里加锁会在回调返回后留下空隙。check 在提交前按依赖顺序接收整组候选，仅核查当前主体、范围、信任、时限、撤销、产品准入和最终预算。检查不产生外部副作用。全部卸载仍要提交空计划和空许可集，并经管理者核准。
5. 发布成功后通过 `bind` 获取新句柄。执行端逐次 `resolve`，再按宿主规则检查实际对象、参数及审批。任何缓存的操作名均不能替代这些步骤。先前已进入执行的调用由执行方收尾。产品可将 `generation()` 纳入操作版本，在控制权或策略变化时调用 `invalidate_plans()` 作废待审计划。该操作保留当前活动句柄，独立撤权仍须执行端处理。

| 失败 | 恢复方式 |
| --- | --- |
| prepare 返回 manifest 错误 | 按原候选下标查重、补齐依赖或解除循环，再核对原件。 |
| grant 返回 Denied | 核对来源、修订和去重操作集合。获得对应授权后可在同一有效计划重试签发。 |
| publish 返回 Stale 或 Denied | 当前注册未变。跨表、过期、缺项、重复或混用其他计划的许可均不能继续。重新准备和授权。 |
| publish 返回 Rejected | 查看 Product、Budget 或 Cancelled 分类。原有工具继续可用，确认解决原因后再发起。 |

提交会消费计划及其许可。重复成功发布相同内容也会换代。新会话不恢复旧计划、许可或调用权。没有持久幂等回执，结果未确认时应先核实当前状态。

## 内部实现与边界

- [解码器](../../../src/harness/plugins/manifest/mod.rs)统一执行 F01 有界 JSON 和 v1 具名字段检查。原字节与解析值放在同一个不可变 Snapshot 中，路由和候选通过 Arc 共享。发布无需再打开文件。一个计划最多 64 份各 65,536 字节的原件，另有解析值与索引。旧组、目标组和其他待审计划可能同时存在，宿主限制并存请求数和等待期限，取消时丢弃未提交计划。
- [注册表](../../../src/harness/plugins.rs)持有当前基准与路由。基准在建表、成功变更及作废计划时重新生成。单项写入口先检查管理模式。已切换时文件入口在访问路径前拒绝。旧表单项失败不更新基准。
- [装配](../../../src/harness/plugins/assembly.rs)为每个 Plan 创建唯一的 Arc 尝试标记，Grant 只持有标记与候选下标。提交核对基准、标记身份、许可数和下标唯一性。由于只有该计划能签发有效下标，覆盖全部候选才会继续。重验同一冻结组的拓扑，在临时表生成所有新句柄代次。最后检查成功后，在独占借用内替换整张表、选取项与基准。此后仅析构普通数据。失败释放临时表及被消费的计划，旧表完整保留。旧句柄、旧许可都不拥有快照。
- 该原子性只覆盖进程内同步声明注册。[PL02-H/G 与 PL01-R2c](../../baseline/plugins/assembly.md)另验实际启动器、Coding 版本与审批联动、跨端接管、模型工具总预算，以及真实实例的依赖、异步收尾和释放。声明工具不会创建插件进程。

执行 `cargo test --frozen --lib harness::plugins`、`cargo test --frozen --test plugin_assembly --test plugins --test plugin_manifest --test plugin_manifest_edges`，核查[整组契约](../../../tests/plugin_assembly.rs)、旧入口兼容与内部释放。

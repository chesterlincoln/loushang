# PL08 · 热重载时仍在读取原索引

[设计提案](../../proposals/plugin-generation.md) · [评审入口](../../reviews/plugins/generation.md) · [P04.1](../../reviews/coverage.md) · [任务 C](../../acceptance/product.md)

用户在资料库检索标签，另一位有管理权的操作者要求更换索引。已经开始的只读查询须用原内容收尾，延迟到达的旧请求或批准不得触发新查询。一次替换失败时仍须可用原索引。宿主要能验证何时回收旧资源。PL08 负责 PL02-G 中同一会话内可分段完成的在途读取，对应 H-06。H-03 的真实启动授权仍是产品集成前置。

## 现行依据

2026-12-26 对照指定 lane/gui 工作树 [0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。以下路径相对 docs/internals，仅据架构和公开契约，无 Python 实现、Tests、Examples 或运行结论。

- strategy/strategy.md 第 3–19 行和 architecture/architecture-overview.md 第 20–26 行要求复杂工作可治理、可验证。architecture/subsystem.md 第 287–289 行保留唯一 Agent 循环。glossary/loushang-product.md 第 667–678 行区分选择、内容、能力和执行权。产品决定策略，Harness 管准入，声明不能授权自身。
- architecture/harness/plugin/plugin-lifecycle-plc6-contract.md 第 51–66、128–143 行将贡献交给各自唯一的所有者发布和退役。密封会话允许固定旧代至重启，不能普遍要求热替换。plugin-execution-trust-plc3-contract.md 第 69–78 行区分已经取得许可的在途操作和先行关闭。本节点沿用边界思路，在只读场景把实际首段执行作为启动证据，不采用 Python 的加载机制。
- architecture/harness/capability-dependency-and-mount-lifecycle.md 第 272–289 行的目标契约要求失败回收、依赖存活及显式允许的替换语义。key-designs/plugin-session-lifecycle-convergence.md 第 23–28 行区分退役事实和实际清理。Rust 只验证单一完整、自包含且允许重载的索引，跨进程证据和依赖图换代另验。

## Rust 差距

比较 rust/main@9020541f2a9195b473b76e45c4f22feca06e8d43。[PL01](../../design/harness/04-plugins.md) 发现和预检，[PL02](../../design/plugins/02-assembly.md) 整组换代，[PL02-H.1](../../design/plugins/03-host.md) 核对只读权限。[PL03](../../design/plugins/04-instances.md) 明确只允许同步操作。[instances.rs](../../../src/harness/plugins/instances.rs) 第 74–83、181–231 行禁止移交后台，独占调用返回后才能换代并释放原组。不能由该路径验证尚有在途读取时的切换。[PL04 至 PL05-R1](../../design/plugins/README.md) 处理文本、原生 Skill 和来源。[PL06](../../proposals/plugin-skill-scan.md)、[PL07](../../proposals/plugin-skill-selection.md) 处理扫描和选择。未沿用其评审结论或依赖其实现。

PL08 的反例包括同内容重装使旧票复活、释放在途读取依赖的资源、未启动的旧批准长期占用索引和按代设置限额导致连续重载无界积压。真实目录、依赖与版本协商、审批关联、模型预算 C-01、跨端接管、重启与失败清理留在 P03.2、P04.1 和 PL02-G 的联调清单。未改变当前 Rust 或 Python 公开契约。

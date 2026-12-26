# PL03 · 换代时谁释放已在用的插件实例

[设计提案](../../proposals/plugin-instances.md) · [评审](../../reviews/plugins/instances.md) · [原差距 PL02-G](assembly.md) · [用户工作](../system/practice.md)

## 需求依据

复核指定工作树 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。只读现行设计与公开契约。按 strategy/strategy.md、glossary/loushang-product.md 和 architecture 下 architecture-overview.md、subsystem.md，产品选定贡献、策略和受信实现，Harness 维护会话能力和准入，不引入第二套 Agent 循环。以下文档相对 docs/internals/architecture/harness。

- plugin/plugin-lifecycle-plc6-contract.md 的选择、批准、发布和退役各有归属。plugin/plugin-execution-trust-plc3-contract.md 的启动权还要匹配作用域、来源及配置。plugin/plugin-support-matrix.md 仅列出受限的执行路线，不能从合法包推定可信执行。Rust 沿用声明和宿主编入的实现，不通过声明指定可执行文件、加载代码或继承依赖权限。
- capability-dependency-and-mount-lifecycle.md 的目标设计要求先拥有依赖，失败或取消时逆序清理，替换须有稳定引用或重建依赖闭包。采用同一会话整组重建。当前 v1 没有完整工厂、配置和依赖绑定指纹，不能因同摘要复用旧实例。此处没有构造过实例的引导图。
- key-designs/plugin-session-lifecycle-convergence.md 的 R2.1 已区分家族记录、准确所有者和实际清理。这里只让单一所有者在同一进程释放可无失败析构的资源。跨进程、异步释放与持久状态仍须由真实资源所有者核实。未查 Python 实现、测试或示例。

## 现状与本期判据

Rust 起点 4c08a6332 的 [v1](../../design/production/01-capabilities.md)、src/harness/plugins.rs、tests/plugins.rs 和 examples/plugin.rs 处理声明启停。到 0b3fe5f5bed38cd5bfc9a5f0817ffe5d074de66c，[PL01](../../design/harness/04-plugins.md) 已校验来源和包依赖，[PL02](../../design/plugins/02-assembly.md) 的 Registry::publish 原子替换注册表，但 [阅读室](../../../examples/plugin_assembly.rs) 的查询数据另由调用者持有。旧 Handle 失效无法证明阅读索引被释放。[PL02-H.1](../../design/plugins/03-host.md) 在 Coding 宿主核对了票据、快照和工作区只读权限，不能管理新工具自带的索引或缓存。

| 编号与使用者 | 影响和独立验收条件 |
| --- | --- |
| PL03，PL02-G 的会话内同步部分，P04.1、S06/S20、J07/J13/J25，B/C | 阅读室经管理者批准本地查询与内置词表。先建词表再以其导出值建查询索引，同一代复用实例。缺许可时无构造。后项失败或发布前取消只逆序释放新组。逐次核对真实参数，拒绝和旧代无执行。替换、空组、撤权和关闭后均能从实际资源所有者验证释放，另一会话不受影响。 |
| PL02-G 余项，P03/P04、S20、J25 | 共享资源租约、异步和在途操作、清理失败、进程中止与恢复仍待真实执行方接入。核对版本与配置闭包，未知结果不得自动重试或宣告完成。 |
| PL01-R2c、PL02-H.2，P04.2/P05–08、J01/J12/J13/J25/J29/J34 | 产品与 AppHost 仍要接入受控工具、命令、提示、Skill、角色和方法，验证真实方法与第二装配复用同一循环和治理。四端重载、跨目标、接管和重启必须用实际写权、审批与模型请求验证。 |

本轮独立宿主不改启动器、Coding、旧公开入口或 Python 格式。原型释放与失败隔离只覆盖同进程受信同步实现。不得将其计为 [B/C 整体验收](../../acceptance/product.md)。

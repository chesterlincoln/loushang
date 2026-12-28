# 22 Plugin 与 Extension

一个插件可以同时提供技能、资源和可执行扩展。用户希望一次启用插件，运行时仍需分别判断每项贡献能否接入。例如，允许读取说明文档不等于允许加载同一软件包中的可执行代码。

## 安装、启用与运行

| 环节 | 要核验的内容 | 失败时保持的边界 |
| --- | --- | --- |
| 安装 | 来源、制品完整性、依赖及发布回执 | 未完整发布的修订不能成为可选版本 |
| 启用 | 操作者的选择、作用域和产品允许的贡献类型 | 保存的启用意图不能代替实际准入 |
| 绑定 | 能力声明、信任、依赖和当前运行配置 | 未通过检查的贡献不得取得活动接口 |
| 调用 | 当前上下文、有效的注册和动作权限 | 旧上下文失效后不能继续调用原接口 |
| 停用 | 解绑贡献、撤销路由、释放受管资源 | 已保存的工作记录仍由原记录组件管理 |

插件标识用于选择和追踪贡献来源。清单不能自行授予信任，停用也不能撤销已有的外部影响。Extension 表示通过扩展接口接入的行为。各能力仍由所属组件管理，插件不能直接接管宿主的注册表或生命周期。

## 刷新失败时如何保留原版本

支持分阶段替换的宿主先准备候选版本，对声明做预检，再发现资源并暂存贡献。新运行时状态和资源一起发布，随后按启用顺序的逆序停用旧扩展。发布前失败则撤销候选变更，保留原有绑定和资源。发布后若旧扩展清理失败，只重试未释放的部分，已发布的新版本继续生效。

例如，修改技能说明可以只更新资源。若修改改变了当前依赖图中不能在线替换的提供者，预检应拒绝此次刷新，并报告 `extension_graph_provider_restart_required`。诊断可指出受影响的能力位置，避免输出凭据或环境值。

安装、执行与热更新各有适用条件。设计允许的贡献类型和当前宿主已实现的类型，需逐项核对。

**设计依据**　[插件架构](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/plugin/architecture.md) · [执行信任](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-execution-trust-plc3-contract.md) · [扩展运行时](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/extension-runtime-core-boundary.md) · [代次替换](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/extension-generation-lifecycle-boundary.md) · [能力准入](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-capability-admission-pap4-contract.md) · [制品发布](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9b-contract.md)

---

[← 能力组合与替换](21_capability.md)　·　[目录](00_index.md)　·　[Skill 与资源发现 →](23_skills_resources.md)

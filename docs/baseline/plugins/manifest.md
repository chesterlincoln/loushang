# PL01-R2a · 选择本地能力包前能检查什么

[提案](../../proposals/plugin-manifest.md) · [评审](../../reviews/plugins/manifest.md) · [上游 S06、S20](../system/upstream-scopes.md) · [真实工作路径](../system/practice.md) · [覆盖 P04](../../reviews/coverage.md)

## 上游和职责

核对指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，下列路径相对 [docs/internals](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。与 [a52b07cee197 摘编](../../references/README.md)对照，产品的工作组织、执行和治理分工仍适用。以当前分支的插件文档状态为准。只核对设计和公开协议，未读 Python 实现、测试或示例。

- `strategy/strategy.md`、`glossary/loushang-product.md`、`architecture/{architecture-overview,subsystem}.md` 界定工作目标与产品装配。Product 决定领域准入、选择和执行语义，Harness 管理会话、能力与权限。插件声明可独立选取的贡献。完整产品包另有描述、工厂和装配契约。
- `architecture/harness/plugin/{README,plugin-support-matrix,plugin-authoring-guide,plugin-lifecycle-plc8-contract}.md` 区分工件验证、产品准入、选择与消费。原生提示或 Skill、数据 Wheel 和显式准入的只读 Worker 各有入口和限制。原生 Method 另走加载器。PLC8 有数据式作者接口，PLC9 有限路径已有证据，V3 仍属提案。Rust 保留分阶段证明及同一内外声明契约，遵守[本地主机约束](../../design/01-system.md)，不引入 Python Wheel、任意代码、隐式下载或 Market。
- `architecture/harness/plugin/plugin-declaration-foundation-plc1b-contract.md` 明确声明不能自封来源信任、运行身份或权限。包内描述、宿主认定的来源组和尝试身份分开。Rust 将格式版、内容修订、宿主来源分开，后续再结合范围、策略、依赖闭包和尝试代次。
- `architecture/harness/{capability-catalog,capability-dependency-and-mount-lifecycle}.md` 区分只读投影、纯规划、事务绑定、活动实例。Rust 的包 ID 依赖只能证明选包顺序，不能由此认定能力实例、版本兼容、挂载或资源释放。S20 的能力图、回滚及受限 Skill 根仍要单验。

## 到用户任务还有哪些差距

Rust 基线 `e66eb056b1f4155f7c5d26539c64698b116ba088`。重审[原声明设计](../../design/production/01-capabilities.md)、[Registry](../../../src/harness/plugins.rs)、[启动器](../../../src/launcher.rs)、[Coding](../../../src/production/coding.rs)、[示例](../../../examples/plugin.rs)和[测试](../../../tests/plugins.rs)。原有 install_file 读取显式单文件，install 已改变注册状态，inspect 需要安装过的 Revision。enable 才查活动冲突及依赖。旧测试分别覆盖旧句柄、未授权、循环不能启用、文件替换、越界声明和单包启用原子性。以下编号登记为 R2 必交差距，按消费者分别验收。

| 编号和责任 | 影响和反例 | 判据 |
| --- | --- | --- |
| PL01-R2a · Harness，P04.1、J13/J25、B/C | 用户在授权前不能按目录找包并看到来源、请求的操作和依赖。已安装同名包挡住替代方案。缺依赖与循环都只报 Dependency | 本节点。显式目录只列名，选择后读取受限快照，内置包同样检查。整组预检明确定位冲突、缺项或实环，能给出稳定顺序。失败和成功都不改变旧会话 |
| PL01-R2b · Harness 与产品，P03/P04.1、J07/J13/J25、C | 旧更新要先停用再移除，Revision 只有 id 和摘要。启动器只接受单文件与读操作摘要。来源、依赖、权限或策略变化可能让旧决策失配 | 以受检快照和会话代次准备新装配，显式重授权，过期拒绝，失败保旧，切换与撤销阻止新调用，旧句柄失效，在途收尾、资源回收及重开实测。真实能力图与包图分别验证 |
| PL01-R2c · Production、Harness、AppHost、四端，P04.2/P05/P06/P07/P08、J01/J07/J12/J13/J25/J29/J34、B/C | 旧工具只映射 read、write、verify。仅合法声明无法保证最终工具集可供模型使用，见 F07 的 128/129 边界。方法、资源和第二装配缺实际消费 | 产品准入具体行为、命令、提示、Skill、资源、角色与方法。发布前验证整组工具预算与签名，失败保旧。验证多端诊断和选择、两目标隔离、重载与卸载、第二种非 Coding 装配。方法待 P05 回验，原生资源按各自契约验证 |

上述 b/c 是后续联调义务，仍需按独立可验收能力拆分。只在 a 核查版本 1 本地 JSON，不承诺 Python 格式互读、任意版本协商或多个根之间的自动优先级。此取舍不缩减 [P04](../../PRODUCT.md) 或[任务 B、C](../../acceptance/product.md)。

原型 `legacy_probe` 实测旧 `Registry::install` 会接受位置数组 `[1,"library",[],[["lookup","Get a book","read"]]]`。旧版承诺与数据文件均以具名字段描述清单。新入口拒绝该输入，返回 Schema。此探针只用于复现旧差异，不将位置数组固定成今后行为。旧入口及启动器在 PL01-R2b 统一准入前必须核查并封闭绕过新预检的路径。

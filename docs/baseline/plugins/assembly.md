# PL02 · 整组换代时能否继续使用旧工具

[前一节点 PL01-R2a](manifest.md) · [提案](../../proposals/plugin-assembly.md) · [评审](../../reviews/plugins/assembly.md) · [S06、S20](../system/upstream-scopes.md) · [工作反例](../system/practice.md)

## 依据与差距

在指定工作树复核 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。延续[前一节点](manifest.md)对战略、术语和职责的核查，以下为 [docs/internals/architecture/harness](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness) 下本节点新增核对。只读设计和契约，未从 Python 实现、测试或示例推导接口。

- `plugin/plugin-lifecycle-plc6-contract.md` 规定组合只表达产品请求，不能直接启用贡献。持久期望、选择、准入、实际发布和退役各有责任方。Rust 当前只接入本会话内的声明发布，产品在提交点判断是否准入整组，不以选择行为代替启用。
- `plugin/plugin-execution-trust-plc3-contract.md` 明确作用域、来源信任、授权主体和配置闭包必须匹配。该文讨论可执行信任。这里只借鉴隔离身份和临用复核，Rust 不因此接受可执行插件、持久授权或跨会话继承。
- `key-designs/plugin-session-lifecycle-convergence.md` R2.1 将会话家族协调、精确代次退役与实际资源释放分开。注册记录不能证明运行实例清理。Rust 旧声明没有进程或回调资源，移除只能证明会话注册释放。
- `capability-dependency-and-mount-lifecycle.md` 的构建事务准备增量、失败逆序释放、成功后封闭，热替换须有稳定引用或依赖闭包刷新契约。Rust v1 取完整目标组统一换代，覆盖依赖者和同名同内容的保留项。本节点不以包拓扑声称完成 S20 实例图。

Rust `336b9604a9877a9a4287663483d7e49f885d4db5`。[预检](../../design/harness/04-plugins.md)得到冻结候选和顺序。[旧 Registry](../../../src/harness/plugins.rs)只能逐个安装原始字符串或再读文件，逐个授权，未持有来源。旧 Revision 只能区分包 ID 和内容。[前次差异探针](../../reviews/plugins/manifest.md)实测位置数组也可安装。旧 [v1 合约](../../design/production/01-capabilities.md)仅承诺具名字段声明和显式授权，保留合法对象、原始摘要和单项注册行为。修正未声明的宽松输入，不自动迁移它。

| 本期必交项 | 用户影响及负责方 | 验收反例 |
| --- | --- | --- |
| PL02，PL01-R2b 的声明装配，P04.1，J07/J13/J25，B/C | 资料阅读产品要把已检查的磁盘包和内置包一起换代。现有同 ID 替换先卸旧包，后续冲突或拒绝会中断服务。Harness 负责会话注册，产品负责准入 | 文件变化不换掉受检原件。内容相同而来源不同、依赖重选、不同会话、过期计划不可复用授权。提交拒绝或取消保旧。成功后新句柄可解析，旧句柄失效，移除释放注册。旧写入口不能绕行 |
| PL02-H，PL01-R2b 的产品接入，P03/P04/P06/P07/P08，J01/J07/J13/J25 | [启动器](../../../src/launcher.rs)仍按单路径和摘要启用 read。[Coding](../../../src/production/coding.rs)取可变引用即更新产品代次。[治理](../../design/harness/02-governance.md)另持逐次授权 | 启动器及会话管理统一走装配入口，显式关联来源、策略与会话写者。将变更投到真实工具签名和待批调用，验证旧请求、跨目标、撤销和重开。四端展示来源与错误，不把未知控制输入给模型 |
| PL02-G，S20 与实际贡献，P03/P04.1–2/P05/P06，J12/J25/J29/J34 | 声明没有实际 Provider、进程或引用计数。旧别名无法证明新行为。产品需要受限资源、角色、方法和第二装配 | 由真实执行者验证实例版本、范围、依赖寿命、绑定失败逆序释放、在途收尾及再启动。PL01-R2c 另验具体贡献、128/129 最终工具预算和第二种非 Coding 装配 |

PL02-H 和 PL02-G 是后续汇合责任，不能以当前内存模块替代。PL02 使用资料阅读宿主独立校验请求的操作和来源，真实消费别名并分别处理产品拒绝和逐次执行拒绝。二者在[产品 B/C 任务](../../acceptance/product.md)还有实际模型及项目验证。

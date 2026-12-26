# PL07 · 按原选择预览 Skill

[外部契约](../../proposals/plugin-skill-selection.md) · [评审](../../reviews/plugins/skill-selection.md) · [上次质量测量](../../reviews/plugins/skill-scan.md#d1-独立核对)

2026-12-26 核对指定 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，docs/internals 无本地差异，仅据设计和公开协议。术语表的 Skill 条目和架构总览、子系统职责将其作为资源内容。产品确认来源、启用及用途，Harness 维护有效选择、代次与读取，客户端不自行选取后备来源，Agent 不负责资源发布。

- [RCP5](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/plugin/resource-catalog-rcp5-contract.md#L23-L78) 要求读取绑定一代，描述符、有效来源及正文证据一致。列出元数据不授予读取权。完整状态投影由资源所有者生成，保留未生效候选的身份与原因。
- [ARD-021](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md#L34-L53) 要求摘要涵盖选择及覆盖状态，刷新失败保旧。上游 Graph、持久化代次和历史读取格式不作为本 SDK 的兼容承诺。

Rust 比较点 34efe71253f0e1d44aa120f5d82b04439884224e。已有 [PL04](../../design/plugins/05-resources.md)、[PL05](../../design/plugins/06-skills.md)、[PL05-R1](../../design/plugins/07-skill-roots.md) 规定显式包整组预检、原生选择和逐次用途批准。PL06-D1 记录 fingerprint::selection、Library::discover 和 Library::load 的 CRAP 分别为 19、11、11，三者行覆盖均为 100%。选择编码揉合不同来源和状态，发现混合遍历、准入与提交准备，读取在回调里重复组织回执。已有内部错配测试只单独改变修订、正文摘要、状态和路由，未核实条目种类、字节数和来源各自不一致时的拒绝。不据测试缺口推断已发生错误交付。

PL07 归 Harness 资源包，关联 P03.2、P04.2、J12/J31 和任务 B/C。用户先确认引用规则，再重新加载原文或切换项目。相同报告换代后旧票仍须失效，落选来源变化也应可见，冻结的原件和规范化正文要能分别核实。本节点只验证受信 Linux SDK。采用已存在的 PL05-Q1 扫描器作基准，另在 [PL06 设计原型](../../proposals/plugin-skill-scan.md) 上验证组合，未把 PL06 视为已通过前置。PL05-R2、PL04-C、PL01-R2c 仍须处理持久证据、禁用与别名、真实用户选择、发送、并发撤权及多端恢复。

D2 复核仍以相同上游和隔离 SDK 为准。至 Rust 5b97f85e7805b1ba2792cd708d2740e53a1e0847，已提交的 src/harness/plugins.rs、src/harness/plugins/、src/foundation/json/ 和 docs/design/plugins/ 相对上述比较点无差异。主仓未提交的构建配置不作为 SDK 输入。固定目录内的原生文档、同名副本和两个显式包共同构成选择，报告摘要不能单独证明选中的来源可以预览，也不能证明被压制项无法绑定。须从宿主的同一份计划继续核对实际交付。

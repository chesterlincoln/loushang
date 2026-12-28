# 05 架构设计原则

架构评审首先检查变化会影响哪些调用方。模型升级、产品增减、客户端切换和进程重启都很常见。稳定的契约应让这些变化局限在各自负责的范围内。

## 用变化检验设计

| 变化 | 必须保持的约束 | 设计选择 |
| --- | --- | --- |
| 更换模型提供商 | 上层仍能识别消息、工具请求和结束原因 | 由 AI 适配提供商协议 |
| 移除 Coding | 其他产品仍可使用共用执行机制 | 由产品向 Harness 提供领域策略 |
| 模型已能自行制定计划 | 权限、证据和完成标准仍有效 | 将规划策略放在可调整的能力或产品配置中 |
| 压缩长对话 | 仍能查到已受理的工作、结果和依据 | 将工作事实独立保存，摘要保留必要引用 |
| 客户端重连 | 不重复创建运行实例，不凭历史扩大权限 | 分开处理历史读取、绑定和当前执行准入 |
| 更换界面 | 相同操作遵循同一组控制与错误规则 | 将操作语义留在共享契约中 |

## 扩展应有明确边界

新增扩展点前，说明需要替换的行为、允许访问的状态和失败后的处理方式。例如，产品可以在模型调用前选择上下文，但不能据此改变工具审批结论。Agent 循环的事件顺序由 Agent 统一定义。

## 哪些事情必须留下证据

产生外部影响的操作需要区分提议、授权、实际执行和结果。启动请求发出后，调用方即使没有收到回执，也不能据此认定进程未启动。恢复逻辑应先寻找可关联的原始记录，无法确定时标记为待核对，避免自动重复执行。

模型自评可以帮助寻找遗漏，验收仍需产品核对 Work 关联的证据。单独保存工作事实需要管理引用和留存期限，但使对话压缩、终端切换与事后验收能够独立进行。

**设计依据**　[恢复操作核对](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-007-resume-native-effect-correlation.md) · [架构原则](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/loushang-architecture-principles.md) · [循环归属](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md) · [历史与授权](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md) · [工作事实](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)

---

[← 领域模型与生命周期](04_domain_model.md)　·　[目录](00_index.md)　·　[总体架构设计 →](06_architecture_overview.md)

# R01 · 首次使用时离线查模型

[实施清单 R01](../../work/01-runtime.md) · [黑盒提案](../../proposals/r01-offline.md) · [正式身份契约](../../design/ai/01-catalog.md)

## 对照起点

Rust 取 `rust/main@00a284021407a2e4a837b3dae8a380b382964dd4`。本地 `lane/gui` 实查为 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，下列三份文档工作树干净。仅核设计和公开契约。

- [S02 领域模型](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/domain-model.md#L76-L92)允许两段文本选择。模型可跨端点同名，多个候选必须报歧义，偏好和顺序均不能代选。
- [AI 公开设计](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/loushang-ai-public-api-design.md#L269)区分未找到和歧义。Rust 的字符限制、排序、错误文案及编译快照属于本地约定。
- [J15 首条消息前选模](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/appserver/README.md#L3-L18)要求只读查询与提交分开。AI 提供身份及声明，工作区、草稿、会话和授权由上层管理。本次不推断 Python 的实际联网行为或数据兼容性。

## G02、G06 与缺口

| 证据 | 复核与去向 |
| --- | --- |
| [旧 AI01](../../reviews/ai/01-catalog.md)及 [R2 身份两轮](../../reviews/ai/r2-identity.md) | 旧记录含超时、修订和后续三方结论，不能证明现行五席和当前材料覆盖。R01 设计、实现均重开，旧件仅供复查 |
| [AI33](../../reviews/ai/provider-readiness.md)及[44 行清单](../../../scripts/readiness/tests/matrix.txt) | 仅复用身份和协议两列。准备请求已有独立评审记录，未在这里逐份审计原件或沿用其结论。整包、目录声明及协议的 G06 仍开放 |
| [隔离脚本](../../../scripts/check-sdk.sh)、[示例](../../../examples/select_model.rs)与[精确恢复](../../../tests/identity_r2.rs) | 可单独导出 AI。旧示例无参数筛选流式工具绑定，输入唯一简写只输出完整 ID。不能直接比较同名端点的协议和能力，也未对照独立清单核全部简写。原型复用现有查询 API |

R01 的硬前置是 G02。当前仅提供 AI 查询片段，G01 全树映射和 G02 总体验证仍由集成负责。R02 负责覆盖来源与回退，R03 负责凭证，R04 负责实际请求能力。P07、P08 需复验查询不创建会话、不发消息和歧义后的选择。以上均不由本次离线证据放行。

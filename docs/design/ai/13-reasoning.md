# AI13 · 模型推理开关与原生等级

[基线及反例](../../baseline/ai/reasoning-controls.md) · [完整契约](../../proposals/ai-reasoning.md) · [公开示例](../../../examples/reasoning.rs) · [测试矩阵](../../../tests/controls.rs) · [评审记录](../../reviews/ai/13-reasoning.md)

## 调用方法

运行 `cargo run --frozen --example reasoning`。使用者先在冻结的 Model 上查询 `capabilities().reasoning_requirement()` 与 `declared_efforts()`。未声明返回 None，空列表明确表示没有可调档。调用 `model.resolve_reasoning(&choice)` 可在本地检查一个选择，成功后把**原始** choice 写入 `options.generation.reasoning`。内置适配器可用 prepare 进一步检查编码。自选适配器可在 prepare 调用相同解析方法，保留未指定开关与显式请求的区别。

| 选择 | 目录决策 | 传输约束 |
| --- | --- | --- |
| Default | 未指定默认值时为 ProviderDefault，否则使用原生默认值 | 维持 AI08 的提供商默认值与 adaptive 条件 |
| Enabled | 取明确的活动默认档，或唯一活动档。没有唯一选择时保留无等级开启 | 无等级仅在可表达独立开关时可用，不能按列表顺序选档 |
| Disabled | 模型支持推理、未强制开启，且允许关闭或列出 none | 独立开关或明确列出的 none，无法表达时报 Unsupported |
| Effort(level) | 必须明列。none 还受强制开启限制 | 无法编码时拒绝，不替用户改为其他档 |

例如 qwen3.7-plus 允许关闭，但当前 Responses 绑定未提供 none。目录解析成功，HTTP 预览会拒绝。此时可以提示用户选默认或其他声明充分的绑定，不能静默改变请求。自定义传输可按实际服务协议支持更多开关。解析和预览均不验证服务可用性。

## 内部约束

严格解析私有目录声明，再穷举映射到公开 Capabilities。保留原有 bool 和 Vec 读取，存在位参与相等性。继续以冻结的整份绑定比较授权和私有历史的适用性。同名同地址若声明由缺省变为 false 或空列表，旧 HttpAdapter 拒绝，新绑定也收不到旧的私有推理。公开文本的使用仍须上层授权。

新行为收紧未声明能力的关闭、未声明等级和多档无默认请求。旧调用者应核对声明，不能用 false 的旧读取结果判断必然可关闭。相对档位、预算式推理、真实提供商兼容、会话选择与跨端授权仍需分别验证。

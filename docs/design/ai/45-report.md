# AI45 · 读取结构化检查报告

[基准与反例](../../baseline/ai/r05.md) · [R05 设计](../../proposals/r05.md) · [设计评审](../../reviews/system/launch.md) · [示例](../../../examples/report.rs) · [公开契约](../../../tests/report.rs) · [本地回环](../../../src/ai/http/tests/outbound/report.rs)

## 获取报告

运行 `cargo run --frozen --example report`。三个合成绑定各用一份独立目录，向同一个问题返回 `{"passed":false}`。示例使用实际 HTTP 编码器，把网络交付替换为内存回复。三行均应显示“离线报告 未通过”，提醒核对检查记录。退出码 0 表示示例读完并写出了报告。输出失败时程序以非零状态退出。

普通回答用 `complete`。需要约束字段时，对同一个已批准的模型调用 `complete_structured(model, context, schema, options).await`。只在成功后读取 `report.value`。用 `report.reply.origin()` 追溯模型和协议。检查结果须由验收方另行核实。SDK 不决定工作状态。

1. 从受信目录选择已声明 `structuredOutput` 的绑定。**升级前复核外部 Messages 配置。** 旧版即使声明支持也会拒绝编码，新版可实际发送。未确认服务能力时保留关闭。内置清单的 44 条绑定不变，[AI30](30-wire-matrix.md) 的拒绝结论仍适用于其中 10 条 Messages 绑定。
2. 宿主核准地址、账号、历史、正文和 Schema。属性名、枚举、说明等都会发送并可能记录，切勿写入秘密。Schema 必须可信、可编译并满足目标服务限制。SDK 不推断服务方言。可用 [HTTP 预检](44-http-options.md)核对完整组合，设置 `streaming: false` 和 `schema: Some(&schema)`。
3. 实际调用用[已授权的适配器](43-authorization.md)替换示例中的 `Offline`，由宿主提供真实凭证和记录器。准备时拒权不会记录和发送。记录后撤权可阻止提交，已有记录仍保留。预检成功不授予权限，也不能保证服务接受。

## 如何判读

| 结果 | 处理 |
| --- | --- |
| 成功，`passed` 为布尔值 | `false` 是明确的否定报告。两种取值均需核查原始证据 |
| `Truncated` | 即使截断前的文字恰好是合法 JSON，也不能采信。核对预算 |
| `InvalidOutput` | 检查缺字段、错类型、重复键、无效 JSON，或模型是否转而提出工具调用 |
| `Protocol` | 包括 Messages 拒答或未知停止原因。保留错误，不能转为否定报告 |
| `Unsupported`、`InvalidInput`、`Limit` | 核实能力、输入、约束和正文预算。远端 HTTP 400 也会报 `InvalidInput`，用[传输记录](42-transport.md)区分 |
| 取消、超时或送达不明 | 先查调用记录和远端回执，避免重复发送。沿用[重试与尝试上限](15-retry.md) |

失败后先核对已发生的交付，修正条件并重新取得必要许可，再发起新调用。服务拒绝 Schema 时不会自动删约束、换协议或改用提示重发。

## 实现与复验

[通用检查](../../../src/ai/invoke/validate.rs)在准备、记录和发送之前核对模型能力与 Schema。[HTTP 编码器](../../../src/ai/http/prepare.rs)只决定表示方式。Chat 沿用严格格式或已声明的 JSON 对象加提示，Responses 沿用 `text.format`。Messages 在 `output_config.format` 写入 `type: json_schema` 和原样的 `schema`，与可选的 `effort` 分别赋值。普通请求省略格式字段。手工预览 Messages 流式加 Schema 仍报 `Unsupported`。不增发旧版标志，不更改工具和缓存。

格式与其他字段一起序列化，按最终正文检查 16 MiB 上限。实际调用冻结准备结果，记录器与发送端共用。接收端沿用[结束原因](22-chat-messages.md)与[严格 JSON 检查](19-response-json.md)。完整结束、没有工具调用且通过本地 Schema 校验才交付值。

按 [AI26](26-package.md) 准备仅含 AI 的工程，保留 `data/lab.json` 等目录数据，复制 `tests/report.rs` 和 `examples/report.rs` 到同名位置。运行 `cargo test --frozen --test report` 和 `cargo test --frozen --lib http::tests::outbound::`。公开测试统计准备、记录和发送次数。回环比较三协议同题的普通与结构化请求，核对预览、记录、实收字节和回复来源，另验 Messages 的拒权、超限、拒答、截断及新调用恢复。回环只使用合成材料和本机监听器。真实账号、服务支持及仓库验收另行验证。

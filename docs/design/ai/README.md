# AI SDK

[先跑通独立 SDK](26-package.md) · [从选择模型到拒绝改址](../../../examples/sdk.rs)

- [模型目录与身份](01-catalog.md)
- [Python 能力参考与目标覆盖](../../baseline/ai/README.md)
- [模型目录评审](../../reviews/ai/01-catalog.md)
- [调用、流与唯一终态](02-invocation.md)
- [传输与认证](03-transport.md)
- [显式分层与来源隔离](04-layers.md) · [分层示例](../../../examples/model_layers.rs) · [来源与批量刷新](../../../examples/catalog_reload.rs)
- [R2 身份复审](../../reviews/ai/r2-identity.md) · [分层评审](../../reviews/ai/04-layers.md)
- [端点区域与通道](05-endpoint.md) · [离线选择示例](../../../examples/endpoint_details.rs)
- [历史推理来源](06-history.md) · [离线准备示例](../../../examples/history_binding.rs)
- [内置认证声明](07-auth.md) · [离线认证查询](../../../examples/authentication.rs)
- [生效默认值与上游名称](08-defaults.md) · [覆盖参数示例](../../../examples/model_defaults.rs)
- [目录校验与候选发布](09-validation.md) · [扩展示例](../../../examples/extend_catalog.rs)
- [正文与媒体输入](10-preflight.md) · [离线图文预览](../../../examples/media_preview.rs)
- [回复来源与历史摘录](11-excerpts.md) · [恢复摘录](../../../examples/resume_text.rs) · [读取来源](../../../examples/stream.rs)
- [工具与请求预检](12-tools.md) · [工具撤回后的预览](../../../examples/tool_preview.rs)
- [原生推理控制](13-reasoning.md) · [离线选择](../../../examples/reasoning.rs)
- [调用期限与背压](14-deadlines.md) · [局部预览与取消](../../../examples/deadlines.rs)
- [断线与重试](15-retry.md) · [不确定结果](../../../examples/retry.rs)
- [只读调用状态](16-observation.md) · [观察重试](../../../examples/observe.rs)
- [输出媒体](17-response-media.md) · [候选图片与确认](../../../examples/response_media.rs)
- [用量和费用估算](18-usage.md) · [识别未知费用](../../../examples/usage.rs)
- [接收无歧义的 JSON](19-response-json.md) · [核对结构化报告](../../../examples/structured.rs)
- [并行工具身份和确认](20-tool-events.md) · [观察双提案](../../../examples/tool_events.rs)
- [Responses 确认契约](21-responses.md) · [区分四种回复结局](../../../examples/response_receipt.rs)
- [Chat 和 Messages 结束契约](22-chat-messages.md) · [处理截断和候选工具](../../../examples/stop_reason.rs)
- [出站请求与凭证](23-outbound.md) · [检查工具流选项](../../../examples/outbound.rs)
- [流式帧与字节上限](24-sse.md) · [处置中断](../../../examples/interrupted_stream.rs)
- [账号与调用关联](25-request-headers.md) · [离线绑定](../../../examples/request_headers.rs)

- [记录前核对上下文与正文](27-input.md) · [离线拒绝同名换址](../../../examples/input_gate.rs)

- [具名对象与刷新](28-catalog-shape.md) · [评审](../../reviews/ai/catalog-shape.md) · [保留可用目录](../../../examples/catalog_refresh.rs)

- [工具回填后的预检](29-roundtrip.md) · [评审](../../reviews/ai/roundtrip.md) · [分辨两次限额](../../../examples/tool_roundtrip.rs)

- [账号隔离与三协议传输矩阵](30-wire-matrix.md) · [评审](../../reviews/ai/wire-matrix.md) · [按任务绑定账号](../../../examples/request_headers.rs)

- [回环接收期限与收尾](32-loopback.md) · [评审](../../reviews/ai/loopback.md)
- [内置模型的离线请求清单](33-provider-readiness.md) · [独立选模示例](../../../scripts/readiness/examples/readiness.rs)

- [撤回下一次读取正文的许可](34-attempt-guard.md) · [撤回与取消示例](../../../examples/attempt_guard.rs)

- [三协议断流后的提案确认](35-response-matrix.md) · [流式下游示例](../../../scripts/response-matrix/examples/read.rs)

- [排队与在途请求的目录、账号切换](40-session-switch.md) · [离线切换示例](../../../examples/session_switch.rs)

- [三协议解码与提案确认](41-decoder.md) · [契约与验收清单](../../proposals/decoder-quality.md) · [用量与身份测试](../../../src/ai/http/tests/usage.rs)

- [逐次传输观察与迁移](42-transport.md) · [离线排查示例](../../../examples/transport.rs)

- [发送前复核账号授权](43-authorization.md) · [受管宿主示例](../../../examples/reauthorize.rs) · [本地回环](../../../src/ai/http/tests/authorization.rs)

- [核对 HTTP 请求的有效选项](44-http-options.md) · [跨模型比较](../../../examples/http_options.rs) · [下游契约](../../../tests/http_options.rs)

- [读取结构化检查报告](45-report.md) · [三协议离线示例](../../../examples/report.rs) · [下游契约](../../../tests/report.rs)

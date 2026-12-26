# AI25 · 绑定账号和请求关联号

[上游与差距](../../baseline/ai/request-headers.md) · [设计取舍](../../proposals/ai-request-headers.md) · [公开测试](../../../tests/request_headers.rs) · [评审记录](../../reviews/ai/25-request-headers.md)

运行 `cargo run --frozen --example request_headers`。该[离线示例](../../../examples/request_headers.rs)只用合成值。已有 api_key、bearer 和默认环境凭证入口行为保持不变。

- 宿主确认账号归属和目标后，调用 HttpAdapter::bearer_with_account(model, token, account_id)。仅支持内置 openai 的 coding-responses OAuth 路线。发送时附加 ChatGPT-Account-ID，不能用于外部同名路由。SDK 不核实远端账号权限，错误的认证类别、目标或账号格式返回 Authentication。
- 需要向服务传递调用关联号时，对新适配器调用一次 with_request_id(id)，由它附加 X-Request-ID。重复设置和格式错误返回 InvalidInput。两种标识都限 1 至 128 个 ASCII 字母、数字、点、下划线或连字符。令牌仍使用原认证规则。
- 使用 CallOptions::with_adapter 绑定本次调用。自动重试保持原令牌、账号和关联号。克隆 CallOptions 会共享适配器和关联号。新任务须重新构造适配器。关联号无法防止重复执行。逻辑调用仍以 SDK 的 call_id 追踪。
- 关联号只使用不含隐私的新标识。预览、Recorder、Trace 与监视器均不附加私有头值，宿主必须在构造前核对身份。冻结检查只验证准备好的请求对象，令牌和辅助头由同一内置适配器独立持有，发送时标记敏感并添加。第三方适配器必须受信任。不能依赖日志自动清理调用者主动写进正文的秘密。
- 切换账号或工作区必须重新授权并隔离上下文，见[历史推理](06-history.md)。本地回环只验证实际发送的请求格式，不证明任何用户账号实际可用。

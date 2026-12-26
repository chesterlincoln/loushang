# AI25 · 账号辅助头与请求关联

lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 第 89–111、189–217 行规定调用头和 OAuth 附加头，主凭证不能被替换。loushang-ai-adaptability-design-v1.md 第 38–70 行说明应用管理登录、续期、切换和工作区绑定。账号授权和端点区别由准备好的凭证与模型体现。无需另建协议。为确定辅助头的实际名称，限查同版 src/loushang/ai/auth/sources/openai_codex.py 第 89–106 行，账号存在时使用 ChatGPT-Account-ID。其他上游头只找到通用入口，没有必须开放任意网络头的产品依据。未读取用户凭证和 Python 测试或示例。

Rust fd41d0c91 的 HttpAdapter 可绑定 API Key 或 Bearer，按目录声明附加协议头。现有 bearer 只能表达主令牌。若宿主必须指明账号，无法把辅助身份与令牌一起绑定。预览和记录对授权值应保持不可见。选择模型、账号、发往哪个服务，必须由宿主在授权后决定。不能让项目目录、提示或模型自行替换身份、地址、代理、请求长度或协议头。

用户还需要区分一次业务请求与另一次。AI16 在本地监视、记录中提供 call_id，但不会交给远端。若使用方确需向网关传递某个追踪标识，可按明确用途提供调用级入口，不复用工作区名、会话 ID 或用户正文。Python 的任意头叠加与 Rust 已审查的固定头策略存在差异，应按 SDK 任务和安全边界独立评审。P03 与 P07 仍负责重启失效、账号切换、凭证来源授权及历史隔离。

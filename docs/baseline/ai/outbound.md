# AI23 · 发出请求前冻结的协议选项与凭证

lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 第 89–111、117–190 行包含调用头、缓存、已解析地址、只读请求以及按协议的可用选项。协议适配器不负责账号、凭证生命周期和端点选择。R2 要求真实用户切换模型和工作区时不能转移凭证，且不得以预览成功作为已实际发送的证明。

Rust 6f53bbf71 的 http.rs 与 http/prepare.rs 以绑定的 HttpAdapter 组装非敏感头与冻结正文，凭证单独附加。data/models.json 的 developerRole 被 Chat 使用，Responses 的 instructions 不随此声明改变。fineGrainedTools 和 interleavedThinking 在 catalog/load.rs 做了类型检查，实际映射尚需核实。缓存位置、长期缓存、Schema 约束、系统角色以及工具选择均需要和三协议实际发送的字节比对。调用者能否传自定义头须结合可信来源与授权，避免把凭证复用到其他目的地。

本节点以用户任务、正式协议和现有设计共同核对。区分上游声明、已确认语义与未知兼容行为。继续保留 P03 工作区授权、P07 模型切换与四端实操义务。

公开文档没有明确这三个开关的条件，因而限查同一提交 src/loushang/ai/protocols 的四处实现。_anthropic.py 第 60–120 行与 anthropic_messages.py 第 279–298 行用两个开关构建 anthropic-beta 特性值，启用推理且非自适应时才考虑交错推理。_openai_responses.py 第 45–61、933–936 行和 openai_chat_completions.py 第 763–767 行在模型支持推理且配置允许时才用 developer。上述仅为该版观察，无线上支持证明。未使用 Python 测试或示例。

Rust 既定 Responses 接口见 design/ai/03-transport.md，tests/routes.rs 核实 instructions 的行为。保留此入口，不重复插入另一条指令。是否允许依赖显式配置改变指令角色，需区分已有约定和新增选择。内置目录的声明应由实际发送和拒绝场景验证，未知选项不得当作已实现。

按内置目录逐项核对，三组 Messages 路线共十个模型，全部声明 adaptive。只有 anthropic 下四项同时声明 fineGrainedTools 和 interleavedThinking。按上游 _anthropic.py 第 108–120 行，自适应推理时不注入交错推理标记。因此该声明在当下十条绑定中不产生独立头字段，不能把它当作必须发送的标志。细粒度工具流需要独立核实。静态头允许列表不会接收任意自定义认证或 beta 值，须避免扩展用户可控的请求头面。

在 d71f85f8d 的隔离 SDK 对所有 Messages 绑定变换流式与工具开关，预期启用细粒度工具增量的声明实际没有对应请求头，见 AI23/red.log。细粒度工具流涉及未完成 JSON，仅沿用 AI20 的暂存机制，不能在接收中途授权或执行。

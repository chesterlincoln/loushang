# AI 能力基准

[上游 lane/gui 0ab5bc1c26d9 的 AI 架构目录](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai)相对 a52b07cee197 更新了 domain-model.md 和冻结清单。协议目录与 API 文档作为能力基准。文档未列全模型，补查同一提交的[目录数据](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/src/loushang/ai/model/models.json)，未从 Python 调用代码、测试或示例推导用法。

## 范围和证据

| 能力 | 设计依据（相对 AI 架构目录） | Rust 要验证的外部结果 |
| --- | --- | --- |
| 目录与选择 | domain-model.md、ARD-003-core-freeze-contract.md | 内置与自定义模型，用 provider:endpoint:model 精确绑定。简写必须唯一，冲突列出候选。离线查询与来源变化隔离 |
| 调用 | loushang-ai-public-api-design.md、loushang-ai-top-level-api-signatures.md | 统一上下文与调用选项。完整响应、异步流、结构化输出。按模型能力预检工具、推理、温度、缓存、图像与附件。严格配对，显式修复带诊断 |
| 协议 | core-provider-adapter-contract-matrix.md | OpenAI Chat Completions、OpenAI Responses、Anthropic Messages 均覆盖完整与流式。厂商适配优先于协议通用适配。扩展不改变已绑定端点 |
| 认证与可观测性 | loushang-ai-public-api-design.md、loushang-ai-trace-events.md | API Key 和 OAuth Bearer 注入，保护凭证头。认证生命周期归外层。追踪仅保留安全元数据，排除正文、路径、凭证、工具参数值和原始错误 |
| 可靠性 | ARD-003-core-freeze-contract.md、core-provider-adapter-contract-matrix.md | 限制缓冲，区分整次尝试和空闲超时，取消后停止。仅在可见输出前有限重试。发送前提交已准备请求，失败不发送。调用 ID 跨尝试不变，最终结果只交付一次 |
| 结果 | loushang-ai-public-api-design.md、loushang-ai-cost-estimation.md | 文本、推理、工具参数增量与最终消息一致。中断、静默断流、截断和成功可区分。保留来源、用量和币种，推理不重复计费，缺价显示未知 |

## 固定目录统计

按每个端点下的模型条目计数，同名但不同端点的模型分别计入。12 个提供商，14 个端点，44 个绑定。此表描述上游快照，厂商当前是否开放相应模型需要另外验证。

| 协议 | 提供商与绑定数 |
| --- | --- |
| openai-completions | baidu-qianfan 3、deepseek 2、moonshot 2、kimi-code 3、stepfun 2、volcano-ark 3、zai 3 |
| openai-responses | dashscope 4、openai 5 + 5、tencent-hunyuan 2 |
| anthropic-messages | minimax 3、kimi-code 3、anthropic 4 |

以源目录的身份集合、能力及路由做离线核验。三种协议用独立构造的本地服务验证线上格式与异常语义。真实 Coding 修复按 [V04](../../V1.md) 核验任务结果，评审调用不抵扣。区分 Moonshot 与 Kimi Code 的凭证和协议。其余路线只按实际证据声明支持程度。

## 调用和线路的核对项

- `core-provider-adapter-contract-matrix.md` 将每次请求的记录和整次调用结果区分开。实现仅在首次准备成功后启动调用，预检失败无通知。消费端主动放弃是取消。AI 对传输失败的重试不构成对远端请求去重的保证。
- [Chat Completions](https://developers.openai.com/api/reference/resources/chat) 的流式用量可在独立尾块到达。[DeepSeek](https://api-docs.deepseek.com/api/create-chat-completion/) 和 [Kimi](https://platform.kimi.com/docs/api/chat) 有独立推理内容。Kimi 当前文档要求在工具往返中保留同轮助手推理，上游 Moonshot 端点的 assistantReasoningContent 默认值为 false，模型级声明会将其覆盖为 true。Rust 按合并后的选项在同模型工具往返中保留所需内容，禁止跨绑定复用推理。线上行为须实测。
- [Responses](https://developers.openai.com/api/reference/resources/responses/streaming-events) 分开发出调用参数片段及整个响应完成事件，需要区分工具输出项与实际调用标识。[Anthropic Messages](https://platform.claude.com/docs/en/build-with-claude/streaming) 按内容块索引发送工具输入片段，以消息事件结束。数据必须按完整事件而非 TCP 分包解码。三套协议分别用断流与正常结束作对照。

## 自定义来源的变化

lane/gui 的 domain-model.md 规定同一完整身份按项目、用户、内置的优先级整体替换，保持地址、能力、上下文和默认值一致。同源冲突应拒绝。Rust SDK 支持独立目录与追加绑定，拒绝同 ID 覆盖。启动器只从内置目录选择，不自动信任仓库里的模型地址。后续如加入分层替换，需要独立确认凭证目的地、刷新失败和会话恢复语义。V02 不承诺兼容 Python 的自动发现与覆盖规则。

## P01 首个节点的直接依据

在 lane/gui 0ab5bc1c26d9，ai/ARD-003-core-freeze-contract.md 把目录解析与调用分开，允许自定义目录。ai/domain-model.md 的 Model 与 ModelSelection 确定了跨来源整项替换、完整身份恢复、同源冲突及歧义规则。ai/loushang-ai-public-api-design.md 将绑定置于构造阶段，调用不得切换端点。Rust 现有 with_json 是严格追加，保留这一行为。新增独立的显式分层构建入口，沿用 Rust 声明格式。项目文件发现、相同目录去重、信任确认与凭证存储归装配方。目录声明不被视作授权。Python 的配置历史不自动成为 Rust 持久化契约。

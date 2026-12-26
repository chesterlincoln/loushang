# AI11 · 模型生成的回复与历史摘录

lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai/domain-model.md（AssistantMessage 来源）要求模型生成结果保留协议、提供商、端点和模型。ai/loushang-ai-public-api-design.md 将规范化上下文与模型输出分开。harness/session-lifecycle-runtime-boundary.md 把对话回放与会话生命周期区分开。公开资料没有规定如何把来源不完整的纯文本摘录传给独立 Rust 应用。

## 公开调用和既有消费者

- rust/main@cb6be2aa0 的 ai/invoke/assemble.rs 使用冻结的模型生成 Reply。公开 model 只有可编辑的 ModelId，同名绑定被替换后，凭目录反查不能证明当时使用的协议。仅含推理的 Reply 私下保留模型快照，用于 AI06 隔离，不是公开的回复来源。
- 外部用户可将完整回复转成 Message::Assistant，但不能从获准的历史正文独立构造消息。把正文填成 User 会改变角色，调用同一模型猜测旧回复也无法还原事实。AI09-I1 在独立编译后暴露的 restored_text 死代码警告来自这一差距。
- src/harness/runtime.rs 的 Run::start 严格检查会话绑定中的 ModelId。include_history 默认关闭。显式开启时 history 只取最近四个成功轮次的用户原文和非空助手正文前 4096 字符。src/harness/mod.rs 的 Binding 与 Action::Assistant 没有记录原始协议、完整来源或停因。现有恢复用本轮 ModelId 构造带 Complete 的 Reply，并把截断内容当成完整回复。这里不能推断实际发生了跨账号外发。相同三元组不证明当时的绑定和身份不变。
- src/agent/drive.rs 只需将已发生的工具调用 ID 加入去重集合。纯文本摘录不能产生工具调用、推理许可、费用、停因或成功证据。tests/governance.rs 的既有恢复实测只按旧类型和消息数检查，后续须加严到角色、值和授权。

验收从外部应用保存一段已获准的公开正文开始，重新创建请求，检查角色、次序、不能携带推理或调用、空值与不支持文本的目标，验证同名协议变化后旧响应来源仍可读。对照 P01.3，是否可发送、原始凭证与工作区切换、完整会话重建属于 P03/P07，不因本节点可表达摘录而自动授权。

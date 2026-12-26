# HM01 · 主任务每次模型采样的记录位置

[提案](../../proposals/harness-sampling.md) · [评审](../../reviews/harness/sampling.md) · [AI27](../../design/ai/27-input.md)

P02.1、P03.1。用户请模型查阅目录，第一次返回工具请求，第二次根据查阅结果作答。宿主必须知道每次模型请求依据的是哪一次受理和哪一个已提交结果。如果存储无法接收第二次记录，不应让模型在无记录的情况下继续。

- 上游 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，依据 docs/internals/architecture/harness/session-model-call-closure-boundary.md 的 Per-Sampling Committer、Model-Call Inventory，以及同目录 model-input-persistence-capacity-recovery.md 的 Decision Summary。主请求 MC-01 和工具后续 MC-02 在每次采样时捕获最新叶和修订、Profile 与装配关系，按用途建立提交者。供应方重试复用它。记录和许可必须先于传输。只查设计原文。
- Rust 0e5c53c60 的 src/harness/runtime.rs 在每次 Driver::prepare 时都复制 turn.options.recorder。Agent 的唯一循环会在工具批后重新准备，普通 Recorder 已能看到尝试与有效载荷，但不知道当前会话序号。调用方若旁听 UI 预测序号会把显示进度误作写者事实。现行会话为单写者追加序列，Product::revision 包含方法和插件代次。暂无通用 Profile、Mount 或完整历史事实层，不能由产品修订冒充它们。
- 先交付主任务直接消费的采样位置和记录器工厂，复用 AI27 的单次传输前决定。下一步验证真实持久提交、终局、恢复、容量、稳定来源与跨重启识别。连续输入、摘要、分支与子任务须在各自实际入口核对，不计为本轮通过。旧 Run::start 仍可不接记录器，不能用于声称持久记录。

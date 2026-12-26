# HM02 · 先保存模型能见的两份输入

[AI 的发送前核对](../../design/ai/27-input.md) · [主请求与工具后续](../../design/harness/17-sampling.md) · [用户任务与范围](../../PRODUCT.md)

P01.2、P03.1、P03.2。用户要求解释一次仓库修改时，工具可能已执行、模型重试过、源文件也可能已变化。只靠今天的工作区、目录和最后一条回复，不能重建当时工具返回了什么，或当次准备把什么内容交给模型。需要从受信私有证据核对，不能让旧内容重新成为许可或默认再次外发。

## 设计来源

核对指定工作树 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。以下均为上游 docs/internals/architecture/harness 下的设计文档。未查阅上游实现、测试和示例。

- agent-transcript-profile-boundary.md 第 114–165 行。组件、准备、逻辑终局分开。模型输入没有模型上下文或显示正文投影。逻辑表示要保留系统提示、消息、工具及请求参数。供应方请求与模型可见头信息也需要核对。
- session-model-call-closure-boundary.md 的 Per-Sampling Committer 与调用清单。AI 拥有准备和传输，Harness 在发送前提交。每次重试有独立准备事实，整次调用共用标识。记录完成后仍要复查取消。
- model-input-persistence-capacity-recovery.md 的 Required Invariants、Model Input Payload Version 2、Attempt And Outcome Semantics。逻辑与准备内容分别存证。只允许复用当前可达路径上已核实的内容。超大叶须拆分，引用须限量和校验。重试不能覆盖旧尝试。追加到一半不得冒充已确认准备。没有终局时只能认定结果未知。
- issue-803-incremental-model-call-pipeline.md 标为候选。它解释反复扫描全部历史的时延和转换前缀失效问题，不能将实验分支的速度当成本仓承诺。持久字节增量、生成请求的 CPU 开销、界面响应须分开测量。

## Rust 核对点

a203ac19a 中，Run::start_recorded 在原写者核对会话位置和产品修订。AI 在配对处理与推理隔离后，用同一 Invocation 为适配器和记录器提供逻辑视图。HttpAdapter::prepare 的返回值包含 body 和 headers，其他适配器可有不同布局。记录时应保留准备值，不按接口猜字段再组装，也不能夹带传输鉴权。早期示例只存尝试号和位置。

普通会话 Action 日志尚无 Model Input 事实，日志写入会重验整段历史。不能把每次采样的完整上下文反复塞进普通日志。HW05 属于履约记录，与会话输入的权限、结构和可见范围不同。受信宿主要限制适配器、记录器、读取者和保管位置，区分私密存证与可公开进度。

需要分别验收逐次投影完整性、可核对的增量保管与原路径约束、传输前持久提交、终局与重启查询。重建仅供受信核实，不能伪造可回送模型的 Reply 或根据旧记录启用工具。与 Python v1/v2 或旧 Rust 会话互读均未承诺。

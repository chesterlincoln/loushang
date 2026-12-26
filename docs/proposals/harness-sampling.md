# HM01 · 为一次主任务逐次绑定受信记录器

[现状](../baseline/harness/sampling.md) · [评审](../reviews/harness/sampling.md)

## 公开契约

harness::governance 中已有 Run、Turn 与 Start。新增如下操作。

- Run::start_recorded(&mut self, op: &str, prompt: &str, turn: Turn, recording: &mut dyn Recording) 是异步入口，仍返回 Result<Start, agent::Failure>。在同一会话上走原受理、工具审批、执行与收尾。已有 start 的单个可选记录器用法不变。新入口遇到 turn.options.recorder 已设置时在受理前返回 Failure::Policy，避免静默替换原规则，重放也遵守此检查。
- Recording: Send，唯一方法 fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, agent::Failure>。独占、同步、有界，不可阻塞或产生外部效果。只负责核查和创建记录器。存储失败用 Storage，策略拒绝用 Policy。原样向 Agent 报告失败，无降级或自动重试。记录器执行异步提交。
- Sampling 是不可穷举的借用视图，公开字段 binding: &harness::Binding、begin: u64、head: u64、round: u16、product_revision: &str、model: &ai::Model。begin 是本次新受理 Begin 的真实会话序号，head 为此时最新已提交序号，都从 1 起。round 为本次任务内 Agent 模型轮次，从 1 起。每次受理重新计轮。产品修订非空，模型提供完整冻结配置，不能凭 Binding.model 同名授予外发。记录器不得把这些信息写进公开日志。

## 时序和反例

受信宿主拥有有效会话和运行许可，须将身份、写权和策略变更与任务串行化，且让回调再次核对内容与许可。工厂自身不取得 Session、UI、消息正文或调用权。位置只在原会话来源中有意义，宿主另绑来源、账号和实际装配。不能跨会话副本判断唯一性或据此恢复权限。

1. 已受理重放不再绑定或采样。新任务在 Begin 再进入唯一循环。每次 Host::prepare 验证产品修订和工具一致、会话写者仍有效后，取当前序号，调用一次 bind。即使绑定成功，取消、预检或首次准备失败也可能没有 Recorder 回调。禁止在 bind 中记作已准备或已发送。
2. 绑定成功后，每次尝试的实际记录决定、重试、取消、失败和终态按 [AI27](../design/ai/27-input.md)。一次调用的供应方重试不可重新绑定。工具返回再采样时，必须重新绑定到已提交的工具结果后。不可从消息数量推算位置，已审批工具还会有提案与决定。不得累计提交上一次上下文或跳过记录器。宿主为每次采样保留独立状态，并在 record_attempt 核对调用号与尝试号。框架保证逐次请求记录器，无法强制受信实现不复用自身内部状态。
3. bind 失败终止本次任务，不再准备请求。已受理且正常收尾时返回 Start::Finished，报告携带原始失败。AI 拒绝返回 Failure::Model(CallError::Recording)。写者失效或收尾存储失败时可能直接返回 Storage，不能假设先前工具没有执行。确认丢失须核查原事实。旧入口、受理和日志格式不改。宿主要支持强制记录，必须封闭旧入口，限制受信适配器与手工调用，且单独验证提交与恢复。

## 取消和计数

两个入口都将任务取消信号传给每次采样。即使 Agent 尚未再次获得执行机会，AI 也必须在记录确认后、发送前检查这一信号。单线程执行器内，记录器调用任务的 cancel() 完成后才返回 Ok，必须没有发送、没有重试、报告取消且保留已提交的事实。发送已开始或与取消并发时不得推断远端没有收到。取消后仍须等待原有收尾。报告 turns 只计 Agent 进入采样的轮次，不能推算绑定、持久记录或发送次数。当前只覆盖主请求与工具后续，两者以外的用途须另行设计。

# AI16 · 调用记录、重试跟踪与只读观察

参考 lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai 下 loushang-ai-public-api-design.md 的 Trace、loushang-ai-trace-events.md 的 Runtime 事件、core-provider-adapter-contract-matrix.md 与 core-freeze-target-checklist.md。记录重放设计与回执风险的区分另见[断线重发](retry.md)。

## 上游能力与取舍

1. 追踪同一调用的请求、重试、失败与取消，区分新尝试与已执行的尝试。重试包含计划执行的编号、上限、延迟、原因。公开跟踪仅给出受控字段，排除请求与回复内容、header、凭证、路径、工具值和异常串。Python 有带版本的事件封装，不代表 Rust 应暴露其内部格式。
2. 真实请求可含敏感数据。记录发送前的已准备请求与安全诊断有不同的信任要求。只有上层获准的存储方可以访问前者。用户要看到当前是否仍在等待、已经尝试几次、为何开始重试、何时确认以及已知用量，不应因为诊断需要而向低权限观察者提供请求写入权。
3. 只读查询不应消费文本事件或取得操作权限。丢失诊断不应阻止模型响应、放宽审批或决定是否真正成功。进程外持久化、断线接管和恢复核实分别由 P03、P07、P08 验证，本节点限于同进程 SDK。

## 079808884 的现状

- src/ai/invoke/mod.rs 的 Trace 只包含逻辑调用 ID、尝试号和 Stage。runtime.rs 用 try_send，队满或接收器关闭均会丢失，丢失数不可见。Stage::Retry 的 attempt 是刚失败的尝试，尚未开始的下一次不应冒充已经发送。编号和上游含义不同，旧调用者依赖当前值，需要分别表达。
- 当前唯一结果由 ReplyStream 的 finish 或放弃确认。安全队列丢失最终通知时，独立观察者没有可靠入口重新查询。Recorder 有已知用量和尝试数，但会接触原始请求，还能以失败阻止发送。把记录端口交给展示器会扩大权限。传输释放和完成通知谁先发生需要区分。
- 现有测试 tests/invocation.rs、tests/lifecycle.rs 已涉及空回复、预检、记录、重试、错误、丢弃和事件数量。缺少队列满、只读观察者不延长请求与凭证生命周期、失败与取消后最终事实冻结的外部验证。旧证据只作核查起点。src/harness/runtime.rs 的 Driver 复制跟踪及记录设置，src/agent/drive.rs 的 sample_once 私有持有流。是否向上层转发状态须在各自权限与公开协议下另验，AI 不能越层定义产品事件。

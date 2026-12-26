# AI15 · 连接中断与重发证据

## 当前依据

核对 lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai。

- ARD-003-core-freeze-contract.md 的可靠性要求和 core-freeze-target-checklist.md 第 48–55 行只允许可见输出之前有限地重试，取消须释放资源，队列有界且终态唯一。loushang-ai-public-api-design.md 第 240–247、265–286 行区分协议终态、类型化错误和安全跟踪。它们没有保证等待首块时服务端一定未收到请求。
- loushang-ai-trace-events.md 的 request、retry、error、cancel 描述同一逻辑调用号、尝试、上限、原因和延迟。公开契约只允许安全摘要。错误正文、任意标识内容、输入、工具值和凭证均不得写入安全跟踪。Rust 还需解决重试和实际尝试编号区分、完成通知及满队列可观察性，这部分在 P01.2b 下一节点单独核对。
- loushang-ai-stream-record-replay.md 描述原始流录制、回放服务和 Agent 集成的设想。未从此文确认现行产品已支持全部回放格式。将原始资料永久落盘涉及用户数据策略。SDK 的受信调用记录、公开跟踪与测试夹具须分开。真实执行的证据与核验仍为 R2 必交，不能据此推断已具备历史格式兼容性。

## Rust 与风险

01ee10750 的 src/ai/invoke/runtime.rs 仅当错误为 Unavailable、接收块数为零且尝试尚有预算时重试。已比只检查可见文本更保守，包括已获工具头、用量或结束块。src/ai/http.rs 对请求发送和响应读失败复用 net_error，除超时外都成为 Unavailable。服务端读完整个 POST 后断开、已收到成功状态但响应主体丢失也可能满足这一条件。不能从没有拿到模型块推断没有发生外部工作或计费。Agent 的 sample_once 对成功回复之外的结果不应执行工具。上层重连也不能把丢失回执视为允许再执行。

验证时必须用本地回环真实读取完整请求，分别在状态行前和非空响应体中途切断。检验实际发送、Recorder 与最终错误，包括普通和流式请求。以提供商明确拒绝、未连通目标及自定义扩展主动声明可重试作对照。SDK 无权承诺服务端幂等，用户主动开启重试仍需要分清暂时拒绝与执行结果未确认。

## 回环反例

079808884 的独立 AI 库，仅在单元测试模块下添加本地接收器，不修改传输。cargo test --frozen --lib http::tests::retry 中对 Chat 普通与流式两种模式各自模拟读完请求后直接关闭、返回 200 并声明 900 字节但只写一个字节。max_attempts 为 2。每组实际收取两个完整 POST，记录尝试号均为 1 和 2，最后都返回 Unavailable。不能从本地读完请求推断已在远端计费，但确实发生重复发送。归档 AI15/before.rs 的 SHA-256 为 6130cddd8be2eadb722f3a27fdb3afaa64daf6ca353fc83027569cc6194d304a，red.log 为 5c3541029055837dac8b78171f9a7fe6cbca6fcca8b90f66eaafee8a8681d6ca，测试入口为 src/ai/http/tests.rs 末尾声明私有 mod retry。

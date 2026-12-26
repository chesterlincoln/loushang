# HR09 · 追加输入何时成为会话事实

[交付问题](../../PRODUCT.md) P02.1、P03.1 · [受理基线](queue.md) HIN01.D · [候选契约](../../proposals/input-commit.md)

## 用户的疑问

写迁移计划时我先排了下一份检查，再补充“仅统计未迁移项”。命令交回结果，窗口关闭。再次打开时，哪条已进入历史，哪条仍悬置，哪条还能撤回？不应靠再问一遍模型或再跑一次命令猜测。

## 对照

- zhnt/loushang 的 lane/gui 工作树在 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。仅查 docs/internals/architecture 下的公开设计。harness/application-input-runtime-boundary.md 第 14–46 行把排队、进入唯一提交路径与投影分开。稳定应用消息身份区别于历史序号。同号异载荷拒绝，投影失败可重试投影。上游没有保证队列确认跨崩溃保留，重复提交可能重复执行。不会照搬 direct 的投影保证给排队入口。
- 同版 agent/README.md 第 128–160 行、harness/multiagent/agent-input-facade-boundary.md 第 32–50 行及 [Rust Agent](../../design/agent/03-inputs.md) 要求系统通知单独处理。整批工具收尾后处理补充，完整回复后没有未结责任才可转后续。Agent 决定能否继续，宿主把接受的记录提交后，下一次准备才能使用它。
- Rust 1ea8fcbeedc01813feb72a44d4d81d6a544acf68 的 src/harness/session/inputs.rs 提供有位置的受理和定向撤回，原轮结束后返回 Held。journal.rs 可从会话到队列校验受理位置，反向缺少已提交关联。session.rs 接管活动轮会补 Interrupt。会话仅凭 Begin 无法判断同文的两份请求是哪份被消费。重复 Begin 或伪造 Assistant 都不能满足用户任务。

## 当前差距

本次先验证根会话的文字输入能否在原轮提交一次、查到来源及原文、在撤回后不被取用，并通过真实进程退出后接管的试验。中断发生在受理、工具结果或本地输入提交后，分别核对日志、可撤回性和当时并未完成的工作。不得通过重发填补缺证。

后续由 Agent 和治理驱动核实真实安全点、逐次撤权、采样中断、上下文读入、压缩和预算。AppHost 保管可信最新进度、未知操作和端侧通知。分支、清理、升级和多端接管须逐一复审。此处不推定 Python 文件互读或外部副作用只发生一次。

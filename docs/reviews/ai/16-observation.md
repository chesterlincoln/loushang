# AI16 · 只读调用状态

## 设计 D1

[基准](../../baseline/ai/observability.md) · [黑盒提案](../../proposals/ai-observation.md)。隔离自 079808884，原型只替换 Receipt 中的尝试和用量来源，保留同一个确认入口。两个已独立送审的相邻节点 AI14 和 AI15 会影响发送与错误识别。正式合并时须在最终代码复核时间优先级、状态与回执、错误类别与放弃后的资源释放。

Codex 送审前自评通过。观察不能取得流、接收正文或终止调用，公开类型只有安全元数据。增加专用只读句柄以免向不受信展示方分发记录端口，不新增流缓冲或隐式订阅。原型按一次确认冻结数据。等待时快照给出延迟和下一次编号，取消时维持实际次数。预留追踪位置后释放锁再唤醒，未订阅不算丢失。示例只交出只读句柄。before.log 为初版三项，补充跨调用和已知用量，独立库及三个测试目标 70 项和 observe 运行通过。落地时检查并发丢弃和实际消费者，不宣称进程外观察或鉴权。

本节点初次送审后用户变更了评审方式。DeepSeek 已返回，Kimi 的在途调用在客户端终止，未收到完整回复，该轮未通过。原始请求保持不变，按临时要求分别交由两个新建且不继承对话的独立 agent 重新审查，两者均只取得同一送审原件。不用此前任何一方观点代替新评审。

两名独立评审分别核对原件 SHA-256 与末尾校验词，五视角明确设计通过。两者均指出释放锁再交付可能使旧跟踪晚于终态入队。采纳，正式实现必须补并发中止和终态顺序验证，并保留不持锁唤醒的约束。补取消中断退避、部分用量失败与重试信息示例。上一组未完成的 MCP 回执不作为通过依据。

```text
deepseek | 2026-12-26 02:58:12 UTC | 2026-12-26 02:58:47 UTC | returned
kimi | 2026-12-26 02:58:12 UTC (paired) | cancelled by client at user policy change before 02:59:27 UTC | no reply captured
/root/ai16_design_a | archived 2026-12-26T03:00:24Z | agent returned
/root/ai16_design_b | archived 2026-12-26T03:00:24Z | agent returned
4c4872aebf38bac579139bff21b3a5e17b58ce27307f0106ad5374a76f1237dc  docs/baseline/ai/observability.md
43ab9c4362e3247c39bb8f3927acecae97f9678e2d63ccb785c39ce0ec0f4c37  docs/proposals/ai-observation.md
c15c4095dad4ebaa6fae60abd7ec245f1adfdedb53883eb514369ae74eedfbca  request.txt
34815ed1e845bec2c5389f429ceddabcfc45e9df49f57ba1ed3a32ced5b93b79  agent-a.md
95f2704dfadeb2ce6977e4c5c75a46596f95d73a33503fe0bd39aaf36340c788  agent-b.md
0a38224ebd95f56cc56f0ca6d9940aa1973510c35e06b2362e0b121890777f10  results.txt
2e0386924375a6bfd4a44cf48dc9c20cd502ae2b8a5a72484d05a4e4652dbe24  patch.diff
62481d014051dfa79ac4112a00d6c203fbe89795da0d6f2ac67a00970c0dd434  prototype.rs
d6d65ed276e82f9b061fabaa3da39a035c05b7e3cad07a688950bcaede1f038f  example.rs
159109e6a79df9a3caf828d565a62f9037f69b6c0bbc126f97cff43f321962ac  more.rs
700333a88836bd75025d7bb4fda5d07e9110d60242eddac9bfc9794ed62dbcce  isolated.sha256
221944783ff52016ee12b074ef1cb50d21d2ddc3a09ff10ee9c6ce5b480510f0  before.log
81bd8569b5f9cad53dca369d43799f7a13341f05067e48c930456b708da04dc5  deepseek.md
```

## 实现 I1

Codex 送审前自评通过。基准 ffc5f1e75。实现新增独立顺序发布，状态转换中预留并排队，单个发布方在锁外唤醒接收者。已构造测试令放弃发生在预留与唤醒之间，旧阶段不能晚于确认入队，后续写入不生效。没有引入不受限制的传输队列。追加退避取消、丢失回执保留用量、延迟确认及空块排队恢复原余额的测试，关联 AI14、AI15。用户示例真实展示重试等待，测试关注只读权限和观察者不持有请求资源。通知可能落后于读取，首次运行示例重复打印同一快照，已按快照变化去重。

工作区 check 和 sh scripts/check-ai.sh 含格式和严格 Clippy 通过，主工程和独立工程分别 200 项，17 个示例入口。去重前示例为 negative.rs，去重后重新格式检查、Clippy 和两处运行见 extra-check.log。单个 SDK 的终态确认不证明产品已经能跨端恢复。

```text
/root/ai16_impl_a | archived 2026-12-26T03:04:47Z | agent returned
/root/ai16_impl_b | archived 2026-12-26T03:04:47Z | agent returned
8505f86d51a3adb6b319b28717e8ec97fe807fd0138694bf58c443ee3d1e9a89  src/ai/invoke/mod.rs
2abd9536d081b96c160e86440ab3e593da316da337898a1ed338a1a8b4e6cabc  src/ai/invoke/runtime.rs
6ef604206e216d48dcfd8f396d4b8f62b51025ac35beaa395a3a1002598ab1b6  src/ai/invoke/monitor.rs
1fd7461754d4bc905e7c40db66d072dbda5d344ebfccf8161e43870a8eb59a7d  tests/observe.rs
efacb9b11059704b0b2791e4582cb4122e97df946205d8687b8a3dc9022bab98  examples/observe.rs
4c4872aebf38bac579139bff21b3a5e17b58ce27307f0106ad5374a76f1237dc  docs/baseline/ai/observability.md
43ab9c4362e3247c39bb8f3927acecae97f9678e2d63ccb785c39ce0ec0f4c37  docs/proposals/ai-observation.md
fe821f993fbb60ec82fd566d1d89d049cfb474edf03eff1240ccc63931195d3d  docs/design/ai/16-observation.md
7c52e1bc65ad2d4591376775c6b1bf2fec10f1d064dbc781e33131007d2bf10b  docs/design/ai/README.md
b7bdfc104f64a5d4e40962148e2e798a02daa4d3c1f115e2392b897377fd1525  scripts/check-ai.sh
5c127d149ef931633b7ec2bca3800a1506a4be215d0e09c1cd292cf792829a71  request.txt
4c312c0f9617f068760b98e8a4b59ea7ff878c2e7dce716d62b762c21adf1c20  agent-a.md
2ed9a72d08e5096514aca01fe37c25edcf42d417125f4b605a33d7463e74ed7b  agent-b.md
3d5f54fdddbe47d5b7fa5906652369496b71f80cee5f380007e9914a00c1e02b  results.txt
7106b730f315e94545a69fce23f12ea5ad7a6febb4d21d770df6ea0745f464af  patch.diff
3cd3bcc8f17c30f108c13de70b6d6b8522b8db51052d9a96c77d3580697af2a0  module.log
1c6754274f0edf30b3bd85a1eff58ce83da08b72d3e57aa094f44a75e679ac1d  ai-only.sh
1717b24a9d24ac490dcccdab6eae7bd8ea6f2f0f35465fa33539f0a549619685  ai-only.log
a04d16876b7c2d2e287850c3f3c02809929ecf571476a80d484ffdf13f936b67  before.log
0a6b0128520cf6c9a2070025b58b4b0d58c4bfeb975295907da41fba85ba06db  extra-check.log
d9066bd2814d644435b16fde6764219aeffc8fb0738faf93952f30d79758b43e  negative.rs
```

两位独立 agent 均复述完整 SHA-256 和校验词，五视角明确通过，无实质阻断。终态发布顺序的修复和跨节点回归均获得确认。采纳两次互补用量在监视器、Reply 与 Recorder 间保持一致的建议，登记为 P01.2c 的联合验收项。进程内只读监视器两轮通过，不代替上层鉴权、恢复和实际终端接入。

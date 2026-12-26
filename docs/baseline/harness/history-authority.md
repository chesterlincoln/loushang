# HA03 · 历史可读与实际出站授权

[黑盒提案](../../proposals/history-authority.md) · H-04（本地资料 `docs/remediation/03-harness.md`） · [P01.3](../../reviews/coverage.md) · 历史 F09 探针（本地资料 `docs/package-audit/probes.md`）

## B1　依据与任务

2026-12-26 UTC 核对 zhnt/loushang 的 lane/gui 工作树，HEAD 为 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，相关架构目录无改动。仅使用公开设计文档，未读 Python 实现、测试或示例。以下路径相对 docs/internals。

- strategy/strategy.md 的定位、glossary/loushang-product.md 的 Product 与 Harness 定义、architecture/architecture-overview.md 第 22–35 行及 architecture/subsystem.md 第 599–604 行划分产品、模型接入、单一 Agent 循环、运行治理和工作事实。查看旧问题、按当前策略回答新问题、给指定账号发送某段旧答复是三个不同的任务。
- architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md 第 8–18、67–99 行明确历史证据和当前执行许可分离。只读打开仍要有权、范围有界且不取写权。历史配置不符不必遮蔽本可阅读的记录。当前策略、显式模型意图和重新确认决定能否继续。实现状态为部分完成。
- 同目录 ARD-005-resume-continuation-commit.md 第 86–113 行区分输入确认、通知与模型传输。未知不能触发自动重做。两份决定均未规定 Rust 的账号标识、逐摘录许可格式或网络发送锁。下述本地协议仅为 Rust 候选，不推断 Python 已实现或能互读。

## B2　Rust 缺口与约束

以 `1ea8fcbeedc01813feb72a44d4d81d6a544acf68` 为独立输入。按 [治理](../../design/harness/02-governance.md) 要求，重开发送历史需重新同意，权限或来源变化须另开。按 [AI06](../../design/ai/06-history.md) 和 [AI27](../../design/ai/27-input.md)，SDK 过滤部分推理并可把逻辑请求和正文同时交给记录器。实际账号、工作区、允许的内容和目标由宿主核实。

| 编号 | 固定版路径与位置 | 对用户的影响与验收反例 |
| --- | --- | --- |
| B2a | src/harness/mod.rs 4–11、inspection.rs 36–56、runtime.rs 84–130 | Binding 的模型字符串不足以证明实际出站对象。读快照不取写权，也不证明可外发。原模型 ID 换地址、账号或工作区，旧许可必须在 prepare、记录和发送之前停住 |
| B2b | src/harness/runtime.rs 119–128、156–190 | 开关选择最近至多四对成功问答，正文可能有不宜转发的片段。只批当前问题应只见一条用户消息。只批一份摘录应准确对应来源、角色与内容，不携旧正文、其他问答、推理、工具原文或密钥 |
| B2c | src/harness/runtime.rs 209–248、src/ai/invoke/runtime.rs 220–294、351 | bind 在逻辑采样，重试另做 prepare 并复用记录器。只在审批、入队、bind 或记录时核验一次都有空窗。撤权后未启动的尝试必须为零，曾经过的检查各自计数。已启动或传输不明不得据记录推断送达 |
| B2d | src/ai/catalog.rs 235–294、src/ai/invoke/mod.rs 297–324、414–425 | 完整 Model 不含运行时地址覆盖及实际账号。需要可信传输者说明实际去向，核对正文和最终交付事实。单看模型 ID、正文中的声明或 prepared 回执均无法代替 |

F09 只记录直接嵌入 App 的离线观察。此轮对 Run 路径做独立对照，既不推断默认 CLI 自动换址，也不宣称真实泄露。旧 HA02 指配对策略复查，仍单列。H-04 硬前置 AI-02、H-01 及历史评审、构建隔离缺口均不据此解除。

## B3　已上报变化与失效票同时发生

HA03-D2 沿用 B1、B2 的固定来源。HA03-D1 的 final1 是未通过的历史实验，完整送审卷 SHA-256 为 `4d0ec5122d56242e5b4753a74f736ca0275d9674d930107573fef9a4027ce967`。独立复核对象为该卷 sdk/src/harness/lab.rs 第 97–103、155–175 行。原型先因入队票失效返回 Stale，同时收到的实际来源变化没有存入会话。原来源恢复后，新代已排票和再次排队可能误获发送权。此时真实变化已经由受信宿主报告，超出 L5 的未通知变化范围。应同时观察当前响应、后续会话状态和出口，不以过代票本次零回调判定封锁有效。

# HA01 · 原会话失去写权后还会启动什么

治理任务 H-03a · [设计提案](../../proposals/authority-start.md) · [证据](../../reviews/harness/authority-start.md)

## 需要保住的事实

用户已提出保存两份笔记的请求。另一处故障使原会话的日志名消失。此时用户需要知道还会不会发出问题、收到新的审批、触发已批准的工作，以及重新打开会话会不会再做一次。P03.2 要求控制权撤销和释放可观察。P03 的持久历史不能自行授予权限。任务 B、C 要求保留已知结果，未知时停止重试。HA01 只研究受信宿主在以下交付点已经能够检查到的原存储失权。业务批准、使用文件的权利和原会话写权分别成立。

## 上游与 Rust 的分工

核对 zhnt/loushang 的 lane/gui 工作树，提交 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。以下均为 docs/internals 下的原始设计，未取 Python 实现、测试或示例。

- strategy/strategy.md 第 9–17 行、glossary/loushang-product.md 第 419–427 行、architecture/architecture-overview.md 第 200–216 行和 architecture/subsystem.md 第 130–141 行把持续交付、可追溯治理、产品语义、通用机制和进程所有权分开。Agent 维护唯一循环。Harness 负责治理。产品解释领域版本，Hosting 管理受控进程。
- architecture/harness/tool-execution-binding-boundary.md 第 243–257、607–622 行要求授权和实际执行参数受控，拒绝、过期或中止不得交付受保护动作。architecture/harness/session-model-call-closure-boundary.md 第 140–175、225–247 行要求逐次核实会话位置与装配，AI 保留最终载荷和发送时序，工具后续另算一次采样。
- 上述设计没有规定本地会话日志遭改名时 Rust 回执怎样表示。以下是 Rust 对[会话状态](../../design/harness/01-session.md)、[执行治理](../../design/harness/02-governance.md)、[逐次采样](../../design/harness/17-sampling.md)及[记录确认](../../design/harness/21-preparation-gate.md)的补充。两版均应保留未决意图，不能把通知、应答或重新打开当作新许可。没有格式互通或 Python 行为验证的结论。

## 旧行为实测

Rust 68cf799346a69632f725f155caa4924f1314eb04 工作树叠加未提交的 HR01 与 HM05。用四模块隔离库和公开消费工程，真实 Session 存在私有临时目录。模型仅发出两个合成调用，工具只计数。沿用 [Breakpoint](../../../tests/resolve_identity/faults.rs) 的 committed 回调改名，等 Run 返回后才恢复原件。另在应答和绑定内注入同类故障。表内次数为累积值。

| 失权点 | 失权后旧入口仍做了什么 | 隔离原型必须拦下什么 |
| --- | --- | --- |
| #1 Begin 或 #8 两个 Result 后 | 普通入口 prepare 和 send 分别达到 1 或 2 次，最后仍返回 Storage | 本轮发送和准备，保留两项已记结果 |
| #2 Assistant 或 #5 首个 Result 后 | inspect 达到 1 或 3 次 | 下一项的只读检查或计划构造 |
| #3 或 #6 Propose 后 | 请求批准达到 1 或 2 次，写决定时才报错 | 此次审批与后续检查 |
| 收到第一份批准应答时 | inspect 达到 2 次 | 再次检查和交付 |
| #4 或 #7 批准 Decide 后 | perform 达到 1 或 2 次。报告 Failed(Unresolved)，重开为对应调用未决 | 刚批准项的交付。上一项的真实结果保留 |
| 人为在首次 Recording::bind 返回前改名 | 进入 prepare、record 和 send 各 1 次 | 已绑工厂之后的本轮采样。正常工厂须纯净有界 |

无故障对照为两次发送、两次实际进入、Complete。首组四个断点重开后同操作只返回 #1。这暴露了两类计数盲区。最终 Storage 不能证明没有发送，Agent 报告的工具调度次数也不能证明执行端已经进入。旧 [faults.rs](../../../tests/resolve_identity/faults.rs) 对 #3 记录了一次审批，此次收紧为零。旧测试对 #1 仅核对审批和效果，未检查发送。

上述旧版 Driver 只有 start_recorded 在绑定前取 sampling_head。普通 start 可绕过该检查。Run::append 先验证并保存，再通知宿主。Run::decide 信任通知前的回执，后续申请和执行可能先于下一次写权核验。底层 Session::take_execution 已验证写者，凭据只供报告，Run 未用它交付实际工具。复用它将混淆报告责任并可能丢失凭据。应在原会话对外交付时直接验证当前持有者。

## HA01-D2 · 同一目录撤掉写权限

再次核对 lane/gui 仍为上述提交。上游给出授权、交付与重放边界，没有规定 Linux 私有目录的位检查。[本地会话契约](../../design/harness/01-session.md)和 Session::open 要求由当前用户持有的 0700 目录。交付前，原件仍可读和原会话仍可写必须分别核实。

HA01-I1 的四模块独立 SDK 已在各交付点验证写者，但原检查只验证私有性、对象与内容。非特权用户在 committed 内将原目录从 0700 改为 0500 并保持到返回。目录、锁和已发布日志均未替换。普通入口 #1 额外 prepare、send 各一次，#2 额外 inspect 一次，最后均为 Storage。#4 已进入一次 perform 才报告 Unresolved。空闲写者的 recover 仍返回成功。四项反例均使用本地合成输入和计数，未经真实服务。

在 Linux x86_64 无有效 capability 的同一用户下，用已打开的目录描述符对照九组模式。0500 可以重开目录和读取日志，不能创建临时文件。0300 可以搜索、创建和替换，却不能以现有方式只读重开目录。0600 可打开目录却不能搜索子项。0750 可完成替换却失去私有性。目录保持 0700，日志本身为 0400 时，同目录临时文件仍能替换原件。读取已持有的标记、证明身份、满足目录访问和最终持久化成功是不同的条件。范围和复验见[设计 D6、D7](../../proposals/authority-start.md)。

# 总体设计评审

本次审查交付基线和系统边界，独立于后续每个节点的两轮评审。

## Codex 自评（送审前）

- 产品和用户体验。用失败断言到重新验证的修复任务贯穿四端，显式分开不同客户端和不同在线服务的证据。需防止任务仅改测试或只凭模型消息伪报成功。
- 架构。单循环、会话唯一写者与独立履约结论合理。先落地本地操作语义，推迟跨主机部署。设计节点需明确中断后未配对的工具消息如何收敛。
- 工程。文件版本检查与写入之间仍有竞态，进程崩溃时子进程清理和隔离能力需要 Linux 探测。生产执行器必须验证，不应从原型推导安全性。
- 测试。故障注入要能区分执行前与执行后失联。示例需覆盖拒绝、重新申请与复核，公开操作不能暴露内部审批令牌。当前尚无实现与真实验收结果。

## A0 送审清单（SHA-256）

```text
2210ddfa2fef1b2cce024aedcc81feccccf6daf13aee88c83960112740a598f8  docs/V1.md
4f787158d496abfff37321fdfcd88527d1976f2f3732ee0bfb4216e75829c587  docs/baseline/system/README.md
476e0b1d1edd3d444d009dcc8e60713572bebaaa5dfa51132e764e0d85d6dbd2  docs/baseline/ai/README.md
0d5285e6d7d2f1f754798108353ad49cafca71fee6760a9f8aca6325daaaab50  docs/proposals/system.md
```

## A0 复核准备

DeepSeek 指出执行器、插件隔离、持久化边界和 Kimi 路由不够明确。已补充准入矩阵、崩溃故障点和具体绑定。Codex 复查时将“可验证”的判断与原断言和实际差异绑定，隔离失效不能执行。原型中复验内存拒绝、恢复和待核实路径，真实隔离和落盘仍需后续节点实测。

Kimi 条件通过，要求明确 Kimi 路由、审批与取消竞态、多端写权限、重启去重、Web 凭证过期和桌面导航限制。采纳，补入协议。各端验收增加过期后重连与长差异键盘操作。协议分组小计经独立核对为 18 + 16 + 10（按 Chat、Responses、Messages 顺序）。

Codex 对原型自评。客户端仅使用公开操作，拒绝、版本冲突、未知结果语义可通过独立断言检查。示例仅验证内存场景，未连接模型，也没有真实 IO。已知限制包括内存序号、模拟测试命令、恢复不保留被作废的请求以及无法在原型内解除未知状态。以上均不能作为真实 V04–V07 验收依据。

## A1 送审清单（SHA-256）

```text
22f31f9bbc23e47d6fec34b72a13c26f06e5d93e482a9144bdda72467fc4dcfd  docs/V1.md
053075d88b7b407da2c4e983920d830b4f6274f90bf8dff56e4d9e7c3c63aa00  docs/proposals/system.md
eeeb261b6d718f74783da2f98036c2f43c9c60271863afbc2a12181e534edd5f  prototypes/coding/README.md
94b485cf0303a0ae4ad9538b99fc6ea2be11e6dae45702ee281df8364f3f763e  prototypes/coding/main.rs
518242d9563db54df89b31089097250ef2d39a30b05fea592f54b25df12ea09a  prototypes/coding/session.rs
b043f2ea5dd898259c071fb2bec3ca6c493ca8f5f3147dec38a587e5a959b32c  /tmp/loushang-a1.log
```

## A1 复验

DeepSeek 对四项架构修订认可，指出未知结果无出口会阻断恢复。Kimi 本轮请求超时，本轮未完成。Codex 保留单文件内存原型的范围，新增对未知结果单独追加核实或放弃的操作，原历史不变，必须重新申请才可继续。更换后 5 项测试及两条示例路径通过。重送全部原型与关键边界。

## A2 送审清单（SHA-256）

```text
053075d88b7b407da2c4e983920d830b4f6274f90bf8dff56e4d9e7c3c63aa00  docs/proposals/system.md
cdb3e336b7c9368941a723095ef595de8329aa153dec9b68bc5f12954e7567e4  prototypes/coding/README.md
e164bbe0af446de36f9be162dde4ef05b6e8f251bcf3aa9fa9c86e2b0801c562  prototypes/coding/main.rs
e172c1b0b9f3555436a1f8fbee02022f112cb69c30ec2a17bfd92fd68c30d213  prototypes/coding/session.rs
c2b0be097723ce270099088b1eca8761cb4a61c71aa28b19a82b3b77991d85df  /tmp/loushang-a2.log
```

## A2 结论

DeepSeek 和 Kimi 独立确认审批、隔离、声明式插件、崩溃语义和未知结果处理的设计无剩余阻断。Codex 复验 5 项测试和两条示例路径通过。三方同意进入逐包研发。正式设计收录于[系统契约](../../design/01-system.md)，移除标题中的候选标识，内容保持与 A2 相同。

保留共同指出的实现门槛。实际文件版本竞态、进程隔离与回收、插件更新、重启幂等、跨端接管和持久化故障仍须分别在所属模块复验。内存演示仅通过了设计轮，系统实现与最终三方验收尚未完成。

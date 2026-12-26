# H07 · 导出脱敏的活动历史

[基准](../../baseline/harness/export.md) · [契约](../../proposals/session-export.md)

## D1

Codex 自评通过设计范围。受信产品从指定版本制作非权威副本，固定词表避免拼接任意源内容。验证同一动作结构替换所有秘密及正文长度仍输出相同两种制品，能区分批准与结果未知。已打开的快照不随当前写者前进。独立工程严格检查、两项测试及示例通过。原型只支持示例和契约测试涉及的动作，遇到其他动作报 Encoding，不会回退到原文。正式版仍需穷举状态和动作，统一 JSONL 与中文 HTML 的含义、说明缺项、检查输出上限及部分失败。未覆盖可识别的行为元数据、实际授权和端侧传输。

```text
- 身份为 Codex 独立 agent A，任务 /root/wsid_a。本卷单独裁决，无其他评审意见输入。UTC 从 2026-12-26 08:51:51 至 2026-12-26 08:52:38。首词 Water18，尾词 River81。
Codex 独立新 agent /root/wsid_b，未继承主对话，未调用外部模型。2026-12-26 08:53:00 至 2026-12-26 08:53:37 UTC。校验词 Water18 / River81。request.txt 的摘要为 59f0b203db8aae405d227db742543dd3d72df63c5e3d8fea7462f591c57f48f5。分段通读 1–32、33–235、236–389、390–613，清单 14/14，依赖清单仅核该清单本身及与本卷重叠的两项。仅审本卷，运行证据来自 results.txt，未另跑。
ddacb510b01fe212540fb7c32bdcb71d744435a78c541266fe7c7dd168b3344e  docs/baseline/harness/export.md
bb5af6a00ec30a1c7088fae9f1e472b5f794bd266dd96c3c135bae4f56e2e973  docs/proposals/session-export.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
59f0b203db8aae405d227db742543dd3d72df63c5e3d8fea7462f591c57f48f5  request.txt
e7246c32dcf725fc2c0e068ee439d65ebd2ecd4c8a4937611bf22955d1147fe8  agent-a.md
31a5dd77a4f47ab162a47c83a116d1d28d6892886ff636d2f28ceecaefb77ec4  agent-b.md
6fbf02946d8d7584533ffe12cb89b6547194da47e1eda7022b62dfc82c563e72  results.txt
31e0cf53ecec21c3661f707640a15cd07bfe93b0816ced6109130417a7282d6e  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
7bd07f008f09ff01407be1d5f63a789f7445bf3158e29030dd0945088045ae20  base.sha256
```

D1 两位独立评审均通过。采纳输出阶段和操作词表、可见版本限制、实际权限、字节预检、无外部资源及并发导出的建议。示例注明 recover 仅用于制造一次中断。真实授权、保存权限和发布失败仍须在端侧验证。

## I1

Codex 自评通过。共享固定词表，源内容和标识均不进入渲染。逐项核对所有动作、状态、结案、旧人工解除与引用类型，说明界面与 JSONL 的适用范围。原型扩测实际两项因未支持动作返回 Encoding，正式版原断言通过。主仓 34 项和隔离 16 项、两处示例、严格 Clippy 通过。含 8192 条普通记录及一条收尾，另以内部降低的长度阈值验证结尾与多字节限制。并发检验原快照在写者前进时保持原版。仅限受信宿主制作，未对外传输或接管控制。

```text
Codex 新独立 agent A（/root/export_life_a），UTC 2026-12-26 08:57:46 开始。首词 Water18，尾词 River81。仅分段通读 request.txt 第 1–1574 行（66465 字节），实算 SHA-256 为 `1cf4cd73d394d1ca048d16d23589d7d8b376fff39dd47c4b3e1fc9a50f6f2c28`。按每段路径和原始正文字节去掉额外 LF 逐一复算，顺序及摘要 18/18 一致。覆盖清单 1–5 基线、提案、正式设计及快照与执行方协议，6–9 主工程边界与实现，10–11 测试和示例，12–15 隔离工程配置和导出入口，16–18 两套运行记录、旧版补验测试和失败日志。下列运行结论来自卷内日志，未在卷外运行 Cargo。
UTC 2026-12-26 08:58:28 完成。
实际身份为 Codex 新独立 agent `/root/export_life_b`。**通过 H07-I1，无阻断项。** 限于 43a05bd1c 加卷内变更所实现的单快照报告。
评审时间为 2026-12-26 09:00:08 至 2026-12-26 09:00:51 UTC。
ddacb510b01fe212540fb7c32bdcb71d744435a78c541266fe7c7dd168b3344e  docs/baseline/harness/export.md
bb5af6a00ec30a1c7088fae9f1e472b5f794bd266dd96c3c135bae4f56e2e973  docs/proposals/session-export.md
ce1a8fd12cb7ac04cfe6c7a5408670833d9637f5e1efb2c5ecf28da3ad94cef5  docs/design/production/04-transcript.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
f1f8143c0ce5ded4926c503918a71367391cc82486800edc90df4b38a3cb9cca  src/harness/mod.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
08ab1f6794d6c8e330aafed757ac173fe08918d531cc6ea1a2a57f8c46dca130  src/production/mod.rs
6daed1ee9ed2e1aa1e7bc5c901292be587559724f727c8245a7991d3ea0cb0d9  src/production/transcript.rs
c1a34f1fccff702a913d9fab3fc1de6813295a85176a8e03d8fcc3880bb6f26c  tests/session_export.rs
b7db60e29768866355ac8d74aedaf57e2d097056366d61ab4505a3783546bed2  examples/session_export.rs
1cf4cd73d394d1ca048d16d23589d7d8b376fff39dd47c4b3e1fc9a50f6f2c28  request.txt
12b48754bc2bd76a20eb5551cabd82be765fb6e865b56744ea85c76b186567bf  agent-a.md
87b8e6aa0e56a9cfe63c9492a3261c710020522cbc8fafda2f044ba50141b8af  agent-b.md
574d07c08fab41831a48226b20e6d7a6f31b5477e8b11311e8589ea1585cde1b  results.txt
cb9e7522ff844d5992eeca88896876cee04ac0d05f47e54f9f9b239b293b1814  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
399537924341a19ed98f67604dd0162b764166440c59cdea733d4878e38dd724  acceptance.rs
561a62dd3b1c21b236dfe597d0e669912bc98484b4decb4a0e8ad80aa00fa330  coverage.log
de56ae73177fe29d521c362d96ad8b2339dfccb3f10fde601a6a63f8d5c60e4e  edges.rs
276728acfde9e23a7eda55afce35bf3c8d577fa89e3b601172ef90f84ad0da40  edges.log
```

I1 两位独立评审通过。两位都建议明确检验 HTML 文案和引用。补验 edges.rs 在独立工程复用原测试夹具，检查四类执行方确认、各自中文结论与 #4 的精确内容和位置，全部通过。示例保留交互预览的提示和后续两行数据，不能直接重定向为 JSONL 文件。需要纯格式时使用 export 的返回值，文件写入策略在实际入口评审。编码错误按防御性分支保留，不虚构当前快照可触发。维护事件时须保留 v1 词义，未知版本不能猜读。本节点未验收会话分支、授权或发布。

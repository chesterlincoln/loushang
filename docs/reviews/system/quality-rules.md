# R2 · 评审和工程规范修订

[研发规范](../../../AGENTS.md) · [Goal](../../GOAL.md) · [逐包台账](../README.md)

## 适用范围与处理

基准 rust/main 31cac9ac4。此次仅评审工作规范。Codex 先自评，随后将同版材料分别经 MCP 送 DeepSeek 和 Kimi。三轮均收到两方回执，无产品代码或 UI 变动。评审制度通过不改变旧节点的实际覆盖。不得把索引中历史的本地独评等同于指定模型通过。

| 轮次 | Codex | DeepSeek | Kimi | 裁决与依据 |
| --- | --- | --- | --- | --- |
| RULES-R3 | 通过 | 规范文本通过，提示中段台账缺失 | 不通过 | 采纳 Kimi 的两项阻断。统一拒绝、全体同意、非阻断限制的处置条件，规定原回执和区间索引。补充全文、差异、可访问性与清理条件 |
| RULES-R4 | 通过 | 无文本阻断，建议完善区间记录 | 不通过 | 采纳 Kimi 的增量覆盖反例。仅改变第 90 行时，重新核对 80–100 及受影响调用方，其他区间须有可复核映射。补足缺行、缺回执、缺画面等拒绝判据 |
| RULES-R5 | 通过 | 通过 | 通过 | 规范文本同版明确通过。逐份核对 7 份文件摘要，复算修改差异并比对第 8 项。实际代码、UI、消费者、归档检漏和交付仍须逐节点验收 |

R5 的工作规范第 1–150 行、Goal 第 1–39 行、台账第 1–98 行及卷内其余上下文均按清单覆盖。用户指定每个 crate 和逻辑包须能由独立下游消费。按改动风险选择必要检查，大模块汇合和终验再全量执行。[ub-mode](https://github.com/unclebob/ub-mode/tree/3da62bf3fcfd2034de41f30d920d2739e566171f) 采用作者原版。安装后核对 SKILL.md 的 Git 对象与该提交一致，SHA-256 为 4120873db2e3681ea9b7de4d7105fc9d3406657c9ada91ce77b9b3c4962f3202。

R5 的非阻断意见转入执行复核。QG1 由集成负责人在每轮汇合核对候选文件总数、行数、决策和端状态的差集及历史沿用证据。QG2 由归档负责人在换版与清理前后按 SHA256SUMS 核验解包原件，另算 zip 字节的 SHA-256，保存归档外摘要。QG3 由终验负责人复查历史台账标识、参与者独立性以及真实代码和 UI 的正反例检漏。任一项无法核对时，撤回所涉范围的放行。未将维护建议记为已实测。

## 同版原件


下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
169d37989520328fe670fa6d2ac4a52640cb5f519c07670acc7a2add273bc3df RULES-R3/request.txt
7584a94d44f8779f1e052dfc0396db74267f95949fc12b8767d5d6a844717f47 RULES-R3/self.md
5143739c9d381829bebce9a8010e93f59a57d396111f9dbb37795305b6e4204f RULES-R3/mcp/request-01-deepseek.md
   2026-12-26 12:20:02 UTC -> 2026-12-26 12:20:44 UTC returned 144cd18fc4547f7397225d54afe8bbd839303b1a74811c135b7aaa2757c67d22
9e5ba69019628798c2a260a92c0afc3251286b3670f49de955df23f4a0eeae3c RULES-R3/mcp/request-01-kimi.md
   2026-12-26 12:20:02 UTC -> 2026-12-26 12:22:06 UTC returned 144cd18fc4547f7397225d54afe8bbd839303b1a74811c135b7aaa2757c67d22
66c6dcf5143fb840a089cd6ebade2b5e22972bba7cdd19cf444f25518d6e0862 RULES-R4/request.txt
d1785ca2101409a4054921ee12ce002a9d2bc17d754d63bd9d153e170898cc0f RULES-R4/self.md
7542ed29b8771cf628ad435f5fb4492bf5b091759d1f46b78ea0f861fedf27d7 RULES-R4/mcp/request-01-deepseek.md
   2026-12-26 12:23:11 UTC -> 2026-12-26 12:24:05 UTC returned 19ecf7600e66a99b81c8d2f2471c29c2961f7eb665649e947838621e97436e63
0b47810aa1b20e3771e84183679fbf3d4a7c4f4edae26c5de431a9d95b63bcfb RULES-R4/mcp/request-01-kimi.md
   2026-12-26 12:23:11 UTC -> 2026-12-26 12:27:51 UTC returned 19ecf7600e66a99b81c8d2f2471c29c2961f7eb665649e947838621e97436e63
d7d677dcf721fa2eeb769b6fa879b727b70708c5ea31961b51cf9f36cbd4ccff RULES-R5/request.txt
fb3550e8d472ea51a13d96a503fe57d035df1c4a598b4275a7de61f8c8538e27 RULES-R5/self.md
6ed2227712222e5e7b5a2074f54e40a51742e7c9d681820c1d59ff7e4af848fd RULES-R5/mcp/request-01-deepseek.md
   2026-12-26 12:28:59 UTC -> 2026-12-26 12:29:40 UTC returned d89ae577f54da9f4b6cbe72925c0e3ac3adffbc9c6ccd31e8dc5dc01368f28bc
1e6bf25c98ad2b24c11a37e453b3268519014461ba7a87b86b91a20549729ae5 RULES-R5/mcp/request-01-kimi.md
   2026-12-26 12:28:59 UTC -> 2026-12-26 12:32:18 UTC returned d89ae577f54da9f4b6cbe72925c0e3ac3adffbc9c6ccd31e8dc5dc01368f28bc
```

## R6–R8 · 恢复两名独立 Codex 评审

2026-12-26，基准 719f65b9a。制度文本修订。作者 /root。R6 采纳两位外评对身份、覆盖和历史导航的建议。independent_a01、independent_b01 是原任务后临时追加委派，只作参考。R7 改用独立新建的 rules_r7_a、rules_r7_b，二者及 DeepSeek 均同意，Kimi 指出旧设计和实现可能同批混审，**R7 未通过**。R8 修复此歧义，历史与新工作适用相同的阶段规则。此前同批收到两阶段材料的记录只作补充，不以相同材料免去重新分阶段委派。

R8 作者先行自评。两名只审本轮的 Codex 评审 rules_r8_a 和 rules_r8_b 均新建且不继承对话，没有参与候选开发。分别核对原卷第 1–572 行和 8 项摘要。两条 MCP 实际调用 DeepSeek 和 Kimi，二者分别明确通过。主仓复核前七项原件与第八项补丁。**R8 五份结论通过**，仅限本次工作制度。独评与实际模型回复各自保存，未用子代理替代外评。

| 手工检漏场景 | 按 R8 逐项判定 |
| --- | --- |
| R8 的作者及四份独立回执均在，三份制度全文、差异与上下文同版 | 限本次文本通过 |
| 只保留历史表中 AI28 通过的字样，拿不出冻结原件 | 不能核对范围，重开 |
| 从 R8 清单去掉 B 或 Kimi，或由作者兼任 A | 缺席或身份重合，拒绝 |
| 将 A 限为架构，B 限为测试，或交给两人各读一半代码 | 逐人检查全范围均不成立，拒绝 |
| 同节点两轮混合委派，或设计被否决时已有实现通过记录 | 混合委派不能放行。设计重开后实施结论失效，修订设计通过后重新核对 |
| 只给一份跨节点总评，或仅有一个分片通过 | 缺逐卷结论或跨片核对，拒绝 |

这些是对判据的手工检查。实际候选树的自动检漏、代码与 UI 双向反查待集成。R8.L1 采纳评审对阶段名称及机器可读索引的建议，汇合时由集成负责人检查每项身份、范围、实际回执和跨片关系。R8.L2 产品页的概述不承担排序，按 Goal 和 AGENTS 执行，下次修订产品页同步澄清。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
f4e2a1c96257fae31497a5d6bc725407ebb9b418219c6a24dba2d93536eca775 RULES-R6/request.txt
55562c6b678b3b1fb29f1467f5fe49f004d678780eb848fd1ec6af764eab03fd RULES-R6/self.md
9b9c5731e10aaa185829de82a80466973e6199ebd9896b7ea03b18ffa127d7a3 RULES-R6/mcp/request-01-deepseek.md
   2026-12-26 13:09:38 UTC -> 2026-12-26 13:10:36 UTC returned 4e6a23a1dc1fa6dd890da0424fe75217249502a8c885ea8e79d4f147fa16f06b
4738cd029091db668320947b9468c623557da6c6eaecd64db50591e6b58bacb2 RULES-R6/mcp/request-01-kimi.md
   2026-12-26 13:09:38 UTC -> 2026-12-26 13:11:12 UTC returned 4e6a23a1dc1fa6dd890da0424fe75217249502a8c885ea8e79d4f147fa16f06b
bf6e1c35472ab0a3588f433fdb98ab5c146a196bbfeb4c517fdbb7b4f4a86ffb RULES-R7/request.txt
87147d201ba5381aec3396ce467a04be6c6aeb53326f5fe95c0302b27f9e7d5e RULES-R7/self.md
7aac24fe333528f4113e6a3704b7f25e4be088fc01e3794a433ea39470bff426 RULES-R7/mcp/request-01-deepseek.md
   2026-12-26 13:12:14 UTC -> 2026-12-26 13:13:14 UTC returned 3ab3d54f780950fb46fcfc5ea70ccb18c210c178d65f4895bfe9e45de984d986
5e9d52864ccd24da30f3b04a8aba9317373042cb43248071de77cf04918301f4 RULES-R7/mcp/request-01-kimi.md
   2026-12-26 13:12:14 UTC -> 2026-12-26 13:14:22 UTC returned 3ab3d54f780950fb46fcfc5ea70ccb18c210c178d65f4895bfe9e45de984d986
eea7ec2d40057df4dfc109c6bce25cdbf54427c5e7b7075edea728f613c01dea RULES-R8/request.txt
19420a617bcf58f3633cae430d4dda1f5eb55d21be28d9a866e92b8ac2a60715 RULES-R8/self.md
37c3b6a0a8ddd1430e0c76dc92651e08fcfd62d130ae38827c9663569e5218d4 RULES-R8/mcp/request-01-deepseek.md
   2026-12-26 13:15:12 UTC -> 2026-12-26 13:15:57 UTC returned 6c66a07d5b16e06efc187944430e4fd1019010aa9b0b943c473018ba2ff4cbc5
b9addf6de1078bbea4071f4ada7b3eae8e068bb74919653162c1194c5bedcb80 RULES-R8/mcp/request-01-kimi.md
   2026-12-26 13:15:12 UTC -> 2026-12-26 13:17:06 UTC returned 6c66a07d5b16e06efc187944430e4fd1019010aa9b0b943c473018ba2ff4cbc5
```

独立 Codex 补审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
5ede069af95bdfff8d9cd06b621ab9447bb9633911618c146ea9ebb6731c5775  RULES-R6/independent-a.md
951f8e02292cac586d986ea8cc1219fa4e51e4829c4fe1b670e9e28301c1f673  RULES-R6/independent-b.md
f8e848eaba4438342b98e2ebbee5162a16ab4933e031a30e1c8475f2c7363943  RULES-R7/independent-a.md
cdbe33a221b356995a69e45ea031ebec8a3b302f1c63586139bd6e5880296380  RULES-R7/independent-b.md
5362ebd5c4fcded308ebba317950877b860da4e529914a05a4cdbf48525a8f40  RULES-R8/independent-a.md
9a0e229daa87bc8877f10d017bda4fcaf5e45faf15df412dff4b3ef223cf82ae  RULES-R8/independent-b.md
```

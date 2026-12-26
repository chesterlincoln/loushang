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

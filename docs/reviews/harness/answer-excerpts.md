# HR17 · 不再重发已被后续工具调用取代的初稿

[现状](../../baseline/harness/answer-excerpts.md) · [决策](../../proposals/answer-excerpts.md) · [正式说明](../../design/harness/02-governance.md#hr17-选择可重新发送的问答) · [公开用例](../../../tests/harness_excerpts.rs) · [示例](../../../examples/harness_excerpts.rs)

## 设计

2026-12-27 UTC。受信调用者通过公开入口先提交初稿再要求工具核实，收到了观察结果但没有最终回答。重开并允许携带历史时，下一次 prepare 收到了初稿。原算法会保留更早的无调用答复，错误占用问答名额。现在每次助手消息替换候选，只有成功收尾时仍具备最终答复才入选。保留最近四组合格问答和按 Unicode 标量值截取助手回答的既有上限。新动作须显式决定能否沿用原问题与回答。

HR17-D1 共 46 件，基线 c90dff655。先作作者自评，再新建 hr17_d1_a178、hr17_d1_b178、hr17_d1_c178、hr17_d1_d178。各自核查整卷与全部角色，五份通过。实施前两套离线下游配置以同一受限库运行相同七项及示例。误引应用和领域层被编译器拒绝。换回原算法、改错窗口容量、纳入带调用的文本和选取失败组，分别在请求比对处失败。

- A1、B1–2、C1、D1。采纳。在字段和正式设计标注更早记录可能补位。默认关闭，只有已确认本次选择和接收方时才可打开。问题未按发送总字节预算截断。模型 ID 和布尔值不具备逐项或按账号授权能力。HA03、AI 与 AppHost 在实接前核对权限、预算、目的地和撤销。当前适用于权限与范围均已确认的受信宿主。
- A2、B3、C3。采纳。HR16-prep 的 canary 在 186ba9619 仅验证新增动作的影响。HR17-prep 的 probe 第一次误用旧产物，提前报 Stale，作废。45b654a38 的 clean 强制重编后才命中初稿问题。早期示例使用错误的 ModelId 转换与 Failure 错误传播，编译失败后修订。上述试验均未计作新版通过依据。独立工程须用各自的锁文件和脚手架，复验以清单、实际目标和运行结果为准。
- A3、B4–5、C2、D2–3。采纳。实施时区分离线运行失败和实际请求不符合预期，不回显对话。新增批准后的工具结果、改名、自动中断、重开后是否多写事件的检查。变异与计量结果见下。

## 实现

HR17-I1 共 74 件。首轮使用通用 apply 改名被拒，下游 8 成 1 败，主工程没有可采信结果。保持业务代码和场景不变，改用 Session::rename 并加强断言。复跑时分别等待各目标退出。主工程通过 34 项，包括内部摘录 1、harness_excerpts 9、pairing 7、governance 10 和 app_pairing 7，并运行示例。两套独立下游各通过同九项与示例，复核输入、产物身份、误引拒绝。合成模型准备的请求不含失效初稿，未发往外部。

核对格式、Clippy 和文档。Dryer、Crapper、Mutator 均为 0.1.0。runtime.rs 在 0.8 未报重复，按实际 DA 为 194/198，未命中 249、307、308、313。history、excerpts 的 DA 为 13/13、16/16，CRAP 为 4、7。正式候选变异 19 和人工 -2 在公开测试第 105 行失败。无全分支、全变异或整个运行时通过的推断。

作者自评后新建 hr17_i1_a179、hr17_i1_b179、hr17_i1_c179、hr17_i1_d179，各自完整核对同版并分别签署，五份通过。各项建议已核实，无阻断。

- A1–2、B1、C1–2、D1。保留设计时明确的责任。HA03 与 AppHost 在真实转发、换账号、改用逐项授权或加入补充记录前，须核对实际来源、入选范围、接收方和失效处理。AI 与宿主另验长问题预算、截断字素与拒绝反馈。保留原问题和既定标量上限以维持公开行为。
- A3、B2、C3、D2。异步体和分支无完整统计。摘录以请求实测与故障反证核实，未改驱动校验与展示取消。修改这些路径时由 Harness 维护者补验。现有夹具按末项 Assistant 判断是否自动中断，只适合所列用例。增加其他未完成动作时须逐例给出预期后缀。
- A4、B3、D3。一次性脚本只描述当时分阶段的构建与取证。首次失败、保留库与重试条件均见第 01 件。复跑须由验证维护者重建各阶段目录，重新核对来源、产物与退出状态，不直接在用过的目录上重复执行。


## 原件索引

所有路径相对 R2 本地评审归档。清单给出送审文件、完整行区间、摘要与字节数。request.txt 收录实际各件内容。各回执分别记录时间、身份、实核范围和角色判断。I1 的 tree/ 前缀去除后即对应交付树，prior 为设计原型及反例，first 为首次失败的输入及记录。

```text
c5697281a2549304c5479a7eaf9ee28d2dd12146cf021866cd4deeb8570e580e  HR17-D1/request.txt
9ba8b8ceadea9a5a0fff2d653824788df5d6063222e1c11810b3f8bba327a090  HR17-D1/manifest.txt
52236d3af47e89af80d128cbb2a6105ab5de3c3c3b32c6eb35222d2be40a137f  HR17-D1/self.md
616c35e351e9e8f2129a240ec50cc79d91b546c213d433cf01877e953e8ab3c3  HR17-D1/design-a.md
fee04c7852568bb232d5990a0649edbc76e95360a13679f57ab98fd9941bc7f6  HR17-D1/design-b.md
1c15a7c667614ce3813f77c83d781c7daefbbfb23d08192fcbd31656e246c38e  HR17-D1/design-c.md
cb37c4bb3967219993a2fb0cdbced72a0b3f45fba73c28177e226299bb7c08c0  HR17-D1/design-d.md
941f3835e1dd1f52b479fa696b1f81565afa26d1f2468a144fd7fe3441fdb4c6  HR17-I1/request.txt
f5a036b6bfba9d32224d8b6c29196b66408c4edc35442c92e4526b79235e0c21  HR17-I1/manifest.txt
e99ff759d51abc5a6e98ad47164ee9eabf2e012c0cd147a20935e6af7cf1e350  HR17-I1/self.md
7a8cea3ffefcded1f66e4d7520a3a3832f16d32b85ab69793208ea2e913c7a6d  HR17-I1/implementation-a.md
f3d555c70ed36a89693c6477987a4fe97be97d0db89858e54faf823a79247778  HR17-I1/implementation-b.md
45908849b93211566d24748ab65ab6061b1c70b9655dbdceec3fc1be6f3de023  HR17-I1/implementation-c.md
8be9fed528882d513cb8016a6de0a96c8214b93a1fe8e3386363c43c8c35b960  HR17-I1/implementation-d.md
```

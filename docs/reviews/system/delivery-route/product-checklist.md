# 完整产品实施清单 · 规划评审

[总清单](../../../work/README.md) · [四端操作](../../../work/04-clients.md) · [签收条件](../../../work/05-release.md)

核查 rust/main 00a284021 及 HR25 工作区候选，对照 lane/gui 0ab5bc1c26d9。独立评审范围为实施清单文本。当前能力按静态材料归类，没有重新实测，不授予产品、实现、UI 或任何历史节点通过结论。

主责 /root 负责整体盘点、四端操作、系统与发行、跨包衔接及汇编。inventory_core、inventory_product、inventory_surfaces 分别编写运行核心、领域、应用初稿，均未参加独立评审。原 36 张整改卡不作范围依据。

**结论**　D1 清单设计五份明确通过。467 条直接依赖无环，L16 可回查其余 169 项。

**复核记录**　核过 170 个唯一编号、覆盖 S01–24 及 P01–09、逐端 J01–40。用户路径表首 14 个操作名与指定上游 GUI 首表逐项相符。路径数量、上游 77 个术语和依赖检查只证明清单结构，逐个实际仓库对象和旧决策的重审仍归 G01、G06。

**托管端取回历史输入**　采纳 A1、B01、C01、D-01。U26 的本地编辑与历史模型可在 R18 后验证。根据四端表第 5 行的已有服务接入要求，在 U26 开工及 U23 冻结前由 AppHost 负责人将 J02 查历史列入 U04 的按会话查询清单。按工作区、会话身份和当前可见范围取回输入，U23 同时验证内嵌和托管。U26 交接实测两个同名会话切换，旧查询迟到不得回填新草稿；取回、取消、恢复草稿均为零发送且不重发附件。缺任一服务结果或端侧证据不勾 U26 或对应 J02 格。该处理明确现有回验位置，不让上层实现成为底层的开工前置。

## 版本与证据

下表对应迁移前 D1 的冻结原件，见[随清单保存的评审包](../../../work/product-checklist.zip)。当前工作副本已迁至 docs/work，链接、工作说明和托管历史查询交接另行核对。旧摘要不得作为迁移后文件的摘要。

本机 R2 证据根的 `product-checklist/product-checklist.zip`，SHA-256 `45140f45dee3efeabec3e22ebd765d9c3449f83992dda56fb092a3d4445dea51`，逐字节复核 17 个文件。各版 manifest 列同版 input 的规范、目标、产品、验收、request.txt 和 candidate 六份完整文件。每份 responses 回执按表内身份对应同版全部行、决策、任务和四端操作。独立席不分摊覆盖，未见作者和他人意见。各版作者先自评，随后按并发上限新建无继承 A/B/C，空位后新建 D。研发保持暂停，未调用外部评审模型。

### D1

输入 manifest 摘要 `8642c2d124e84b78ecf729c4633a6c8f92b78bc875db185a3678c1ccc67df4dd`。

| 文件 | 全文行范围 | SHA-256 |
| --- | --- | --- |
| 01-runtime.md | 1–91 | `841f9b5f2043eee9fa55096a6332ed032009ee038e154eea54e9aed8ef223b5f` |
| 02-domain.md | 1–77 | `21b6dc7795c4adbf1e1be8a12185951640ca3ecf912d65fa843b311b5845f68d` |
| 03-app.md | 1–87 | `da0a951459ec86293fc5671b3d779e6f70a9a2996a62a0cd6570469c22c4787a` |
| 04-clients.md | 1–54 | `3cc1346d185e09b9de07ac8d84035accf16b8f55f2d4195b2fd1d77dce57a4de` |
| 05-release.md | 1–37 | `eb645b020a1431e97c72674b2cfdd6cb784dd55037a3b8abddec50db3733cbeb` |
| README.md | 1–60 | `ed77c01374b7c83fbe659d425371f0a7e87ea8e157119eb925bb1dcfd96b12db` |

| 回执 | 身份 | 结论 | SHA-256 |
| --- | --- | --- | --- |
| author.md | /root | 通过 | `b88448e5eb6209d8661c582080aa5cfc0d5ec2fb0178b0cef95fcfcf37a25aad` |
| A.md | /root/v1_arch | 通过 | `3d317713c12952e6fee0e665608ac25a378d7c8cbaf3726f88d53b11257969a0` |
| B.md | /root/v1_eng | 通过 | `e3bbff90a43b7a382eb8774f856e3c073e80597585a0b17bec83475356acd587` |
| C.md | /root/v1_pm | 通过 | `1841ce5fefa118e5f2ccf793dd4d7991ba896f9da556acd4b8bdec9364e83ee2` |
| D.md | /root/v1_qa | 通过 | `3aafd23ab9f47df92684024fe972fb59a771109976c8e54fcb57ce1a9bb05555` |

## 迁移至 docs/work 与 Goal R2 修订

2026-12-28 北京时间。**规划文本通过**。对应 [Goal R2](../../../GOAL.md) 和 [工作清单](../../../work/README.md)，含质量原则、恢复顺序、全部任务与交接、四端操作和签收规则。研发仍暂停。面板只能修改目标状态，仓库内更新了 /goal 正文和派工依据。

主责先完成自评，随后按并发名额先派 A，再并发派 B、C、D。四位均为新建且不继承对话的独立 Codex 评审者，未参与编写，分开读取同版材料并各自提交意见。每份回执对应下表全部行及其中的决策与交互要求。结论仅对规划文本有效。旧清单、存量代码、UI 实物与最终产品须分别核验。

核对以下三处交接建议，均采纳，现有条目已覆盖。保留原有任务和验收成本。

- A 席提醒 L12 的登记和签收时机不同。发行负责人可在 L06 后预登记，签收前须关联 L07–10 至少一个真实模型实例和独立复核结果。复用该实例，无需重复实跑。
- B、D 席提醒 U26 的本地验证范围有限。已核 U04、U23、U26 的交接文字。AppHost 和客户端负责人在 J02 补齐两入口和迟到响应证据前保持待联调。
- C1 指出 J15 的 Web 未登录空态易误读。按 U27、U49 的无凭证查询要求，Web 负责人在 J15 同时展示未登录提示与可查的内置目录条目，核对无认证、无外发。只展示空目录不能通过。

[冻结材料与原始回执](../../../work/work-goal-review.zip) SHA-256 `f95b5ea85b0ddcfa5b060a1e1642142b86b9ecceccd816fbbe86d4516fb14345`。已逐字节核对 16 个文件，`D1/manifest` 摘要为 `a4d05ed86040129b4ffea9a30d2b3f1b43c53a474798f60270aa20afc09a9ec5`。表中路径分别相对包内 `D1/input` 和 `D1/responses`。

| 文件 | 全文行范围 | SHA-256 |
| --- | --- | --- |
| docs/GOAL.md | 1–49 | `14b604633db8d3c125c1418f440787583b727c218a7d3b6722d8fea488896bb5` |
| docs/work/01-runtime.md | 1–91 | `e6d0aba0665887a765dd3b25670cdfc74a3ac95972885b193c2b9a5ca4186ea9` |
| docs/work/02-domain.md | 1–77 | `4b33a57654455d4239ddc8feecefcbc0b97234815458b35d2a93e15ad45ad05e` |
| docs/work/03-app.md | 1–87 | `e2bf436a7729e3ec3f538e11cbb1689e455d718081cab6f458a36d5c36399254` |
| docs/work/04-clients.md | 1–54 | `77b40337057622dca9055ec02d8d089717d43557df72bf77de8eda66ab72a683` |
| docs/work/05-release.md | 1–37 | `a1800df6272a679c9d53d23429238aecdd50be3a8d284e33f69ba31e116e7697` |
| docs/work/README.md | 1–64 | `5842eb5be1c35a46e0b0bc4aaa379b0b9e1d80b3e090b18a448ccce98e19ca3c` |

| 回执 | 身份 | 结论 | SHA-256 |
| --- | --- | --- | --- |
| author.md | /root | 通过 | `e5d2593b08f48f29d3c1afaf6ebc88550d65994a7fa0948c786d2d4a669b97a6` |
| A.md | /root/work_a | 通过 | `170c11180571510aa2f012643ccb7f373213946149372d8d0c1f2d9960fce83a` |
| B.md | /root/work_b | 通过 | `bab3176c1093ece9f8e18cd2f2c43d1bb47a4c451a36bf9c0dd30023562c943e` |
| C.md | /root/work_c | 通过 | `8a581ae026f7ee8692327cc49cd33fb67a05036a92972c6115a7337937702ea5` |
| D.md | /root/work_d | 通过 | `8a4a057e4dc65dc0f3a2e95da28503b5662f8908545480b8c95ac7db02e30f38` |

# GO01 · 首批候选与要求修订

[基线](../../baseline/goal/planning.md) · [设计提案](../../proposals/goal-planning.md) · [逐包台账](../README.md)

## 第一轮 GO01-D1

2026-12-26 05:23 UTC，自评通过，两名独立评审均通过。按用户临时指令暂停 DeepSeek 与 Kimi，不计作外部模型通过。设计轮通过，进入实现。

Rust 依据为 rust/main `20d90ce05558aae919bf173363502f5362e40427` 的 M01、HW01、SYS 与 P05。lane/gui `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 仅核公开设计与交付范围。证据根相对位置 R2/GO01-D1。request.txt 含 19 块完整同版材料及清单，逐块反解和摘要复查通过。self.md 单独归档。原型仅在独立目录给原 HarnessWork 导出 goal，依赖其余内容逐字节相同。未改主工程。

独立原型在 Linux x86_64、Rust 1.100.1 执行 fmt 检查、冻结依赖 check、严格 Clippy、测试和两个示例。11 个 GO01 契约测试、3 个依赖单元测试全通过，goal_batch 和 goal_revision 实际运行退出 0。results.txt 已替换绝对工程路径。未运行主工程回归、上游或真实服务。

| 自评视角 | 决定及依据 |
| --- | --- |
| 产品 | 通过。合成订单任务显示三个要求如何拆成本批与剩余项。调整优先项再确认。修订验收条件阻止迟到确认。仅到首批受理。 |
| 架构与 API | 通过。保留原目标版本与准备依据，核对重取的产品投影。确认、分配意图与 HW01 受理分离。受信宿主负责编译投影、绑定内容、真实人工输入、唯一账本与核权。 |
| Rust | 通过。独占更改，原实例版本，精确重取，成功重试回查原账本。实现轮核实保留容量和竞争。 |
| 测试 | 通过。增加跨模块反例以区分要求修订 2、方法修订 9、候选号 3、确认序号 4 和受理序号 0。错账本、拒绝、重试与方法变化均覆盖。 |
| 使用者 | 通过。试用说明与两个例子走实际 M01 编译和用户范围核对。受理示例按引用取回冻结依据。没有实际授权、执行、跨进程恢复或交付验收。 |

后续需补足满额与多次切换的实现验证。多批与失败证据、重启后未知提交核查和模型规划依赖原工作执行与持久机制，不能由本轮推断已完成。

### 材料与自评摘要

```text
297520aaaa875e915c5b4ef50c393212ab05a85cee448fdba75f6aee59da7614  request.txt
9393fe1645a343de7803a9c850eb50c09d062d12f44e955f240eeba61197cb05  files.sha256
047b4c87540ea06fc1759865f1bd4aff8232cb54006170800b36c193d4ff4280  self.md
f0f675a2edeac623b5ceea606623a8f854557fe0994a50a6c0da22bafb5370f3  scope.txt
e505b831723e1432c5223764327b7d5d056232740d23b09bdc1d3d3c4b9f728d  docs/baseline/goal/planning.md
29b542be119489b1e6da062424f5d9e33bd023f7bf551902ddd8b6edc039864b  docs/proposals/goal-planning.md
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  prototype/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  prototype/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  prototype/src/lib.rs
be8bdf052532f208fede08e09de45d62a3ff2c1a4a6dc56fd52f64a94013249a  prototype/src/harnesswork/goal.rs
5ae6e14566a414ca93e4ecfeceb0a0d91f0915cd166cfcf79364209568ab3ce4  prototype/src/harnesswork/mod.rs
6fe6fe0cb226aa6c99f468950c11919e04c0f5f4240d8a624bbfc2c6f85d5dad  prototype/src/harnesswork/ledger.rs
78c6ef75f009ab5af8fec7c4dfd033919134194bd6308b708b2d906802495455  prototype/src/harnesswork/view.rs
0758fe4bda597cee026af71d88c2a4825fda3d78fed4cb16f1457f39c82d1e62  prototype/src/harnesswork/ledger/tests.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  prototype/src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  prototype/src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  prototype/src/method/graph.rs
a8a63042cbdcd5c1d22ec07a2847496a6e2da7c3a83b0ff30dd519ab8be21a9e  prototype/tests/goal_planning.rs
fb4b1d544d05b7db325acaad3ea36fadf5ee95762d3f194bfbf6da95a2cc03c0  prototype/examples/goal_batch.rs
68be7f4712f667c3920c544d0e439fc950bec7b138a43c9b2b12f58e0bf0d581  prototype/examples/goal_revision.rs
eebb73c91cdfa0af67c47d11384fd67f6651da559fadfed5b17dc893fdca3235  prototype/examples/goal_support/mod.rs
02542cdb2c51fcfbd9bf72502ddfd247008813be06e48023987861634092883b  results.txt
```

### 同版独立评审与处理

2026-12-26 UTC，两位 Codex 独立评审均实算同版 request.txt 与 19/19 块摘要，核对首尾词、全卷 2822 行，按五视角通过，无阻断。仅审阅卷内验证记录。B 首次输出截断后已重读第 182–402 行。

| 文件 | 身份及 UTC | SHA-256 |
| --- | --- | --- |
| integration-review.md | Codex 集成自评，文件时间 05:23:12 | `d5035849d3c758cb34c70c70a343603e7a0a9df0d8e4898b7631428d57d35ea9` |
| agent-a.md | Codex session_revision_a，05:24:17–05:24:56 | `946962c0c826c31885f94b085173d384bc6db6a3355b7e9ad8c21b698ac149d4` |
| agent-b.md | Codex session_revision_b，05:24:21–05:24:56 | `62354a226fb0fa6508ae34aaf11cc45dee51c8507376d6a18aa05cdf4675daad` |

集成自评认可版本、分配与重试边界，要求正式验证容量、并发、原账本和拒绝重试。A、B 都建议按实际长度复制输入，区分审批记录与分配结果，说明首次注入唯一账本及权限前提，展示原约束并限制摘要。两方都建议补同号异账本、满额、方法往返和同版竞争，A 特别要求四个分配标识分别复用。B 强调快照无写权及遇 Unverified 须停止。均采纳到实现轮。真实显示界面和跨进程重开由后续产品与持久节点落实。

## 第二轮 GO01-I1

2026-12-26 05:29 UTC，Codex 模块作者自评通过。两名独立评审待回执，本轮未完成。[正式设计与用法](../../design/harnesswork/02-goal.md)。证据目录 R2/GO01-I1，request.txt 共 32 块，逐块校验过正文和摘要。独立与主工程源码、契约测试、示例一致。主仓依据同上，仅在原 HarnessWork 新增入口和 Goal 独立文件。主仓并行修改其他模块，未执行全仓回归。

| 视角 | 自评与设计建议的落实 |
| --- | --- |
| 产品 | 调整、修订和再确认分别可见。以 outcome 区分已记录审核人和当前可分配状态。明确拒绝耗用候选，不能原样重派。 |
| 架构与 API | 产品投影方法，Goal 校验并协调，工作账本持有回执。assign 文档列明唯一原账本、真实决定、限额、权限和冻结依据。保留原设计，不引入执行或持久端口。 |
| Rust | 校验后复制嵌套输入，减少外部闲置容量滞留。历史有界且优先查重试，原回执逐实例核对。受信宿主仍须约束驻留目标数。 |
| 测试 | 原套件 11 项及两个示例原样复验。另增同事件异账本、满额重取、同一预期版本竞争、方法往返、四类分配标识独立冲突与容量边界。临时副本故意只核回执序号、保留过期确认、保留原始容量，分别触发预期失败，恢复后全部通过。 |
| 使用者 | 正式指南说明操作与准备版本、确认后重派限制、Unverified 须停止回查。示例显示完整只读约束和门槛。临时副本 64 项门槛切换有界摘要，完整条件仍可查，受理成功。 |

独立工程通过格式、冻结依赖全目标检查、严格 Clippy、Rustdoc、5 个单元测试和 15 个契约测试。主工程通过定向格式、检查、严格 Clippy、2 个模块单元和 15 个契约测试。两处各自运行 goal_batch 和 goal_revision 均成功。仅验证合成任务和进程内首批。真实授权与用户输入、多批、失败证据、执行及跨进程对账均未实测。验证日志已替换本机路径。

### 实现卷与自评摘要

```text
738b814785ac13d5adf47c7ca9442e8413f929d5f75e1e6aa13abf90a4c1ae23  request.txt
cd3fcfb47284df97c9584b44bff3746cfcd98f5375fb60d9f850fe720f4d066d  files.sha256
b6c517cf1a5c828b7b870ded683a41fcfcff7e278aac28cc9345b24cabc3e248  self.md
f0f675a2edeac623b5ceea606623a8f854557fe0994a50a6c0da22bafb5370f3  scope.txt
e505b831723e1432c5223764327b7d5d056232740d23b09bdc1d3d3c4b9f728d  docs/baseline/goal/planning.md
29b542be119489b1e6da062424f5d9e33bd023f7bf551902ddd8b6edc039864b  docs/proposals/goal-planning.md
c5167ffe9c5cb0d7e971401a6009700a816e9b9023a1250f1ff13e1f8bd3c001  docs/design/harnesswork/02-goal.md
39cd56937bc352b56e4a99b3a81d9b44f6f31f782f35cf3e3209ca18c94141a6  comparison.txt
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
4a6e9252caa41cb92156d635d1fc47815128d0ef67879a57b3c4f1f378398297  src/lib.rs
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  independent/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  independent/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  independent/src/lib.rs
5ae6e14566a414ca93e4ecfeceb0a0d91f0915cd166cfcf79364209568ab3ce4  src/harnesswork/mod.rs
4b5c5b7ffe886c19446e2ae80c972320c5edb544dfc9551bd183478615994362  src/harnesswork/goal.rs
8141616faf3cca10abf16f5dc79f8221ccbe8a03582640db81f28338dd273e0d  src/harnesswork/goal/changes.rs
6e3642d63094c9195c97f4edec77c50353a9edb87acc83c9aa08859ff904f60f  src/harnesswork/goal/admission.rs
3a919083efebeed071d930eab45d4ef2d0986e2efb4747949335dfd7a02ccdd9  src/harnesswork/goal/tests.rs
6fe6fe0cb226aa6c99f468950c11919e04c0f5f4240d8a624bbfc2c6f85d5dad  src/harnesswork/ledger.rs
78c6ef75f009ab5af8fec7c4dfd033919134194bd6308b708b2d906802495455  src/harnesswork/view.rs
0758fe4bda597cee026af71d88c2a4825fda3d78fed4cb16f1457f39c82d1e62  src/harnesswork/ledger/tests.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  src/method/graph.rs
8187720fbe59a6cde769fd11f77c2fec61932ee6eb7cddbbb7fa215cd8ae813c  tests/goal_planning.rs
5ef518414514fe8c9051e0e51d87369edf3d5b1207de41ce4234b5dbcc8438ef  examples/goal_batch.rs
68be7f4712f667c3920c544d0e439fc950bec7b138a43c9b2b12f58e0bf0d581  examples/goal_revision.rs
122e160fc37703bc33d78ea672d6e7102596478109ca6ab13a6e3b20f7efae4e  examples/goal_support/mod.rs
7175b276d7b95334244cf71087c57dd293683576e73e05ca8b07e527aa56bd7a  verify.py
894310ad557a46bc90cff403d6e993493da2a9191cd0cf8323db7e6c13a40bfb  independent.txt
3d3cded9768442657b0c60f19b12a53aa787feccbeb9ecefbaf1f1476040775b  main.txt
d0c86821e18e1bfcdb74d5609670659d8a5e940c9f820c31b5f32f886ff2713d  replay.py
5a0255b543dabac7d6c1a2eb663c3b07ece7bd331dd9d3f7f46359e45ecd9774  replay.txt
f2e8976746f62f212c4bbe7fbf25e722d38dfb7aa6dbc59f119d739395172b46  verify_faults.py
afb685becdce0091a1f6eb47237684fdca2b637557272212f4c8b265b0975b5d  faults.txt
```

```text
评审人 /root/goal_plugin_impl_a（Codex 独立评审 A）
开始 UTC 2026-12-26 05:31:00
结束 UTC 2026-12-26 05:31:48
Codex /root/goal_plugin_impl_b，开始于 2026-12-26 05:31:41 UTC。首词 GO01-I1-青桐-85，尾词 GO01-I1-暮雪-52。实算 request.txt SHA-256 为 `738b814785ac13d5adf47c7ca9442e8413f929d5f75e1e6aa13abf90a4c1ae23`，181788 字节。卷首 32 块按原字节实算全部匹配。依据 comparison.txt 在内存逆向核对 D1 的契约测试和三份示例源码，四项均与列出的 D1 摘要相符。主仓 Cargo.lock 与 D1 整卷仅有定位摘要，未越界读取。未运行工程，结果取自卷内日志。
结束于 2026-12-26 05:32:40 UTC。
738b814785ac13d5adf47c7ca9442e8413f929d5f75e1e6aa13abf90a4c1ae23  request.txt
34104caac275cf50e889e9280e8c9207afe9b10c898c07117d0de0615733c1f8  agent-a.md
c4bb1aa72e6e51cca24446728ed1e3c833291e763b329c324706a0757b15e527  agent-b.md
b6c517cf1a5c828b7b870ded683a41fcfcff7e278aac28cc9345b24cabc3e248  self.md
4361a41493ee18e8c3a0f2bf9596934b2fffa7c1efa5d327f8833b5f6e4dedfe  integration-review.md
18885b37fdc253e91639ef058fb4d3758f24d078e181d404187226fb04ce96a5  more.rs
29b5f58cfad4b1117e83947b1e53b664b17d53c92daee569f682f454b223cc46  extra-check.log
```

两名独立评审者均通过实现轮，各核实 32 块及 D1 契约和两例的原始输入。接受满载历史内存和回执截点建议，已在包索引注明。补验在第 128 次变更后仍可重取早先的分配拒绝，且未产生新工作。追加来源后重取原工作仍只返回受理回执，截点前缀可回放，错配全历史被拒绝。两项均通过。64 门槛已核对，持续自动核对列入整包检查。工作执行、多批计划、总量治理和持久恢复仍未验收。

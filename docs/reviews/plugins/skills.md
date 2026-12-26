# PL05 · 明示根中的原生 Skill

[现状](../../baseline/plugins/skills.md) · [提案](../../proposals/plugin-skills.md) · [PL04 资源选择](resources.md) · [覆盖清单](../coverage.md)

## 设计轮 PL05-D1

2026-12-26 UTC，Rust 5de267b4aab76c72e5c21319ba9cde0a06ccf755，lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。R2/PL05-D1 的 request.txt 首尾校验词为 IVY-6481 和 ASH-1047，共 355,740 字节、8,311 行、46 块。运行 `python3 verify.py` 核对原件和卷内摘要。复跑请在独立副本执行 `bash validate.sh`。

| 归档项目 | SHA-256 |
| --- | --- |
| request.txt | 46f0db54792c275b9b7b47caf3f64cc850adf574eacffcd7c7c9ea25cfbf702d |
| files.sha256 | c034eb05ac384a23c3369ae7bdedd369a99dbbded8ddb07ae318e98fec736e12 |
| before.sha256 | 407f41fd1059b0310d4d3849ec6840a620970dd2c562f86383c6c4a884578004 |
| results.txt | b6abbab9acc03cebf2ab7759731f4d2e38da2d4c33257eb07faab29befb8af20 |
| self.md | a4af20790a79cba5485beea5f8c58c611b2c81ac4f08ba013d62e3d489eb5e0a |

- **材料**　1–7 为基线、契约、注明出处与全文摘要的上游设计和公开协议节选、已有宿主设计。8–16 为独立工程配置、原件和示例，17–33 为源码，34–42 为测试，43–46 为复跑脚本、输入清单与实测。隔离工程裁剪 Cargo.toml、Cargo.lock、src/lib.rs，给原 resources.rs 增加 skills 导出，在 resources/skills.rs 和 skills/scan.rs 中试验。新增 tests/plugin_skills.rs、examples/plugin_skills.rs、data/skills/SKILL.md。其余工程文件核对 Rust 提交。
- **实测**　早期测试辅助函数给只有 Skill 的 peer 包申请额外 Prompt 类型遭拒，改用精确类型并增加对多授拒绝的断言。锁卷版通过格式、全目标检查、严格 Clippy 和 86 项测试，无失败或忽略。新增 13 项契约测试覆盖真实文件、继承忽略、深度和预算、同级冲突、覆盖不足、同名替换、取消、链接、审批和失效。实跑 plugin_skills、plugin_resources，确认可读取原生正文和包提示，预算不足时刷新保旧，撤销后原票失效。36 项运行输入前后摘要一致。
- **Codex 自评**　11:30 UTC，作者 /root/plugin_resources，核对 46/46 块，五视角通过。明确根和来源等级可解释，覆盖不足阻止同级和低级 Skill 代替。Library 内仅有一个 PL04 目录，实际使用仍逐次核准。受限扫描有额度和文件身份约束，未承诺整树原子快照。示例独立核对原件摘要及使用目的。正式阶段拟改用显式字段构造选择摘要，补组合容量、异常文件、身份变化、释放与主仓回归。

- **集成方初评**　Codex /root，11:31:39–11:31:53 UTC。integration-review.md SHA-256 f1615beacbb92210d171d689ce08ce9a152c315dd7f2f4b13194fe2f57197c16。全卷 46 块核验，认可授信根、优先级与刷新保旧。要求后续验证目录身份、竞态、作用域、可用预算和真实权限。收到独立评审意见后撤回初判通过。
- **独立评审 A**　Codex 新 agent /root/skills_d_a，11:32:06–11:33:33 UTC，agent-a.md SHA-256 651b0c91213a21717ade3a47247e3ee3d63f86d5227a1826d41b100f9dc12aed。未继承对话，五视角未通过。核对 46/46 块与 36 项运行输入，首次显示局部截断已补读 7860–7980 行，未自行跑 Cargo。A1 指出同一对包重名时下标随无关根的覆盖结果消失。建议补倒序、重复提示、压制与正常原生同名、旧票、额度及取消边界，并明确绑定、目录复核、忽略和示例语义。
- **独立评审 B**　Codex 新 agent /root/skills_d_b，11:32:23–11:33:49 UTC，agent-b.md SHA-256 67b4dc84475489b22fc1c9ad674ce7449d313bbe8f8f95ccebc0141b22b4d0fd。未继承对话，五视角未通过。核对 46/46 块与 36 项运行输入，无漏读，未自行跑 Cargo。B1 独立指出同一偏差，确认不会发布冲突内容。建议补覆盖恢复、64 个混合单元、目录更换与停扫证据，说明复核窗口并展示回执及用途拒绝。

**D1 未通过。** 作者撤回原判。初评仅验证了 PL04 Catalog 自身的包冲突，没有验证新 Library 的选择步骤是否拦截原错误。两方指出的问题相同，均采纳。未调用外部评审模型。

### 复现与修订

在 R2/PL05-D2/repro 用 D1 的 36 项原输入，另加 tests/plugin_skills_conflicts.rs。11:34:35 UTC 实跑。base 的第零项提示 outline 与 peer 的第零项 Skill dates 改名后的 outline 重名。默认空根实际返回 Conflict，丢失双方下标。加两个无关文件的可选用户根并设 entries 为 1，包 Skill 被压制，实际返回 Manifest(NameConflict((0,0),(1,0)))。合计一败一过，退出 101。D2 沿用完全相同的两例，均返回双方原始位置。反向应用差异文件重建复现工程，再核对原始 36 项和附加测试。

| 意见 | 处置与复验 |
| --- | --- |
| A1、B1 与混合来源诊断 | 采纳。仅未被压制的原生项与包提示重名由 PL05 判 Conflict。重复提示也统一交给 PL04 包预检。混合冲突、缺依赖和容量不足优先定位显式包自身错误。覆盖正反序、非零项下标、四种种类组合、同时原生同名、压制与正常冲突，失败后旧票和旧代仍可用。保留原生冲突的无位置错误，避免携带路径和内容。 |
| A、B 要求验证覆盖、访问上界和失效 | 采纳。额外两个同级冲突来源不计入装配总数，混合 64 个单元成功，65 个拒绝且原票仍可读。额度足够时较低根的链接报错，耗尽时跳过，改为必需则准确报告触发根及额度。补根替换、最后一次检查拒绝、可选不完整后完整刷新恢复原包且旧票失效。 |
| A、B 要求明确外部用法和时间窗 | 采纳。说明只从 Selected 行按键绑定并复核胜者，逐根复核的时间窗与超额中止时可能尚未完成的目录核查。拒绝模式首尾空白和 BOM 并补测试。示例演示修正冲突后重新发现、读取回执、同一 Skill 准予预览后拒绝准备输入。 |

## 设计复评 PL05-D2

2026-12-26 UTC，Rust 和 lane/gui 基准同上。R2/PL05-D2 的 request.txt 共 404,396 字节、9,246 行，首尾 MAPLE-2873 和 BIRCH-9205。1–7 为基线、修订提案、设计依据，8–16 为隔离构建、原件和示例，17–33 为完整源码，34–43 为测试，44–47 为本次运行脚本、清单与实测，48–51 为上版输入清单、复现脚本、失败实测与差异。复核原件仍用 `python3 verify.py`，复跑在独立副本执行 `bash validate.sh`。

| 归档项目 | SHA-256 |
| --- | --- |
| D1-before.sha256 | 407f41fd1059b0310d4d3849ec6840a620970dd2c562f86383c6c4a884578004 |
| repro/replay.sh | afc25c6e2cb9b7bcf3a564816f8f4c944fe86bad7f2b1af81704ec629ec95050 |
| D1-failure.txt | b1841ac835e097ab5ad55c5853307ae0ff9fc606b377123fe07bb249b0b491e0 |
| D1-to-D2.patch | ff0ae5908fd58aebd6e3931cb4acd14f90fb7d9ef5942f8251b72730f10a9bfb |
| crate/tests/plugin_skills_conflicts.rs | 723e61f761fd1e51b7abb5fceacff3f65b97994d21da24ff3340a38717cbbb11 |
| request.txt | c21e9d82275f0a6aca76e1298e2a96eea14a47ca0b9a44a9caea97f8eba4ec00 |
| files.sha256 | 147daba7bdadb57ef7c05e8b6bb330201b18a8a7f7caea72d3dea0ab4067f9fe |
| before.sha256 | c389a654ca4ed791f59ec9856cff5ddf2c040130b3012fcd08e5512d65372f31 |
| results.txt | 888f4b7d86f6539e6cdee520ff766a747ea12234b0cdac9019d1c0d0b2e020ec |
| self.md | ecc4388ffb319ad58b83a898c97b1f281350ee432508eb632ca963a3f88579b6 |

- **Codex 自评**　11:36 UTC，作者 /root/plugin_resources，核对 51/51 块，五视角通过。明确根来源的选择与包冲突诊断分开，用户可修正重名，原生选择不能替代用途批准。实跑格式、全目标检查、严格 Clippy、93 项测试（含 20 项 PL05）与两个示例，全部成功，37 项输入前后一致。正式阶段仍需复核释放、并存开销、摘要编码和诊断脱敏。

- **集成复核**　Codex /root，11:36:53–11:37:10 UTC，integration-review.md SHA-256 353421f067aa7febccab8a5dd61cbad019176c6d2503f62d9d842a6ec2f0f6e6。核验全卷 51 块并增量审查，确认原始失败与同断言复测，撤回 D1 初判，D2 通过。动态目录变更和预算在实现轮继续验证。
- **独立评审 A**　Codex 新 agent /root/skills_d2_a，11:37:43–11:39:22 UTC，agent-a.md SHA-256 684a0888b95e8faaa9e95e462b16d73a817329641172ceb39f6f2e80267a3c8a。未继承对话，五视角通过，核验 51/51 块，首次显示截短后补读第 636–655 行。由原卷重建副本，亲跑格式、检查、Clippy、93 项测试和两个示例，前后 37 项相同。另反向应用补丁复跑 D1，核对 36 项，确认原始一败一过，退出 101。建议统一说明、正文校验，补容量与包间冲突并发、底层读取计数和混合重名的位置诊断。
- **独立评审 B**　Codex 新 agent /root/skills_d2_b，11:39:34–11:41:47 UTC，agent-b.md SHA-256 9164ff8ad741e12341174b5b0d003e1e5dc12398f031715b7375b8a3e97bc4d6。未继承对话，五视角通过，核验 51/51 块，重建运行同版 93 项测试与两例及全部检查，前后 37 项相同。核对反向补丁重建的 D1 全部 36 项，未运行旧二进制。建议同上容量与计数，并展示刷新失败后读取冻结原文。

B 在 93 项之外另运行探针，回执中记录 SHA-256 8914b46c8ae0b339506e82f164af51f6adfeb7cdc67fccdb529ee26fb08c4c11。以原生文件的私有投影 ID 当作包 a 的 Skill 名，令包 a 与 b 互相依赖。无根时报告 Cycle([0,1,0])，加入原生根后报告 NameConflict((0,0),(2,0))。两次都拒绝且未发布。私有投影的名称与对外的 Skill 名不同，D2 要求私有冲突拒绝，尚未约定该冲突和环共存时的次序。采纳统一显式预检的建议，优先给出用户能修正的包间错误，避免未返回的报告中才有的下标遮盖环。补独立复现与组合断言。

**D2 设计轮通过。** 作者、集成方及两名全新独立评审均确认，无未决阻断，未调用外部评审模型。实现阶段采纳共用字段校验、底层计数、组合容量、目录变化和示例回读。跨来源 Conflict 新增位置会改变已审公开错误类型，延期到有多来源定位需求的 PL05-R 再做黑盒设计。默认根和 Git 边界推导留给 PL05-R，真实配置、调用、输入证据和跨端任务留给 PL04-C。

## 实现轮 PL05-I1

2026-12-26 UTC，主仓定向运行起点 3555b3df09e35fbdee123154b5dff03a35cdc0f9 加本节点改动，lane/gui 同 D2。R2/PL05-I1 的 request.txt 首尾 LINDEN-7361 和 POPLAR-4267，共 513,998 字节、11,830 行。[正式设计](../../design/plugins/06-skills.md)记录使用、决策及实现。核对原件用 `python3 verify.py`，副本复跑用 `bash validate.sh`。1–13 为设计、原型对照和依据，14–28 为构建、夹具与示例，29–48 为源码，49–60 为测试，61–63 为旧宿主及消费者，64–74 为脚本、清单和实测。

| 归档项目 | SHA-256 |
| --- | --- |
| request.txt | 3529e0476f3ba60186ea93953aca4a1017615faf95f0753c3e360d978a6cfbe2 |
| files.sha256 | b244313bedbb91f51c6d530dbfbdec2ed8283edd3173e70a5fb8db7888ea6ac1 |
| before.sha256 | b42ba985fea84c79dce6c8497685848115526e3037af8ea2853ffb33e43f1a53 |
| main-inputs.sha256 | 136c203ec73810362d6d653b9a235eaf6ab11aaeb2d7c1d1dbe16fe85df99ebf |
| sources/d2-observation.txt | f96eefc21f9018c17a4f86934cf6b3fe81ad86bd55e2dd8c237245bd01e29753 |
| replay.txt | c862128293acfa1ea2b0fdb48ced1865f53745008f6aec7b7f17d73a7530bba0 |
| results.txt | 5f72ca119052cf0728acb8ca1f15c2700979a1de557a8382ae1475badd7a8c04 |
| main.txt | 97681bb3f1b111d1bbd493cc8d0774dcf21d71cb0402057e761119ea4cfe485d |
| peak.txt | a1d797d600c4c1924274b5fc12b850924101bc2bae0d39cb843f99f9ee98649b |
| self.md | 40192d9c67c1ace650d71afd09080a0ed23174db71b83083a860601a95f86672 |

- **对照**　独立编写 tests/plugin_skill_edges.rs，SHA-256 b19e73700e516617cf70a7ee839e3be4aa62971eef942d5939d09b1b9623f4e0。在 D2 原 37 项上重现环诊断被私有路由重名遮盖。I1 复用 Registry::preview 先借阅显式候选，再装配混合组。同一测试及原 20 项契约、原示例通过。示例再补改盘后刷新失败仍可重核并读取原冻结正文。见 sources/example.diff。
- **实测**　早期内部测试夹具路径少一级，修正后完整复跑。主仓插件定向格式、check、严格 Clippy、117 项测试和 9 个示例成功，隔离工程格式、全目标检查、严格 Clippy、102 项测试和 8 个示例成功。前后核对主仓 49 项、隔离 48 项不变。单独运行 64 份原生大正文替换、混合超限及包自身冲突测试，调试构建进程最大驻留集 15,352 KiB，未据此设置内存上限。
- **Codex 自评**　11:47 UTC，作者 /root/plugin_resources，核对 74/74 块，五视角通过。共用说明和正文校验。受控替换根目录、超额停止迭代和读字节、用途与来源核对、释放及脱敏已实测。保留宿主串行治理和防并发修改的前提。未执行主仓全量、真实模型与跨端产品验收。

- **集成初评**　Codex /root，11:48:34–11:48:42 UTC，integration-review.md SHA-256 7f5e552439e88d232bff811ee4d18be10c02ef48581fa3dff18d95c7c981dda9。核验 74 块与全卷，认可预检、授权与失败保旧。复核 B1 后撤回初判通过，确认超额名称也受原契约约束。
- **独立评审 A**　Codex 新 agent /root/skills_i_a，11:49:01–11:50:34 UTC，agent-a.md SHA-256 d52f8db23f3862bc48216c64483c7e9ef0c65ce2f1b3d697d2e0bf4f64f6276d。未继承对话，五视角通过，核验 74/74 块，无漏读。亲自核验摘要、差异与日志，未自跑 Cargo。认可显式预检及统一选择，建议展示同文不同根的落选状态，补仅撤销一次便使原生未决计划失效的独立测试。
- **独立评审 B**　Codex 新 agent /root/skills_i_b，11:50:15–11:52:11 UTC，agent-b.md SHA-256 b73250ef314bf60113d4a5fc0c421f75fcd5c659e8e057113c2e69eb2688ef95。未继承对话，五视角审查，结论未通过。最初核验脚本误读取块首行，已修正重跑，显示截短的第 3 块已补读，核验 74/74 块。实核清单、示例差异与日志，未自跑 Cargo。B1 指出已取得的非法名称会因额度而跳过检查，可能把路径故障降级成可发布的首次不完整计划。建议再验证读取字节不含脚本及旁置文件，示例核对代次、名称和种类。

**I1 未通过。** 作者撤回原判。原有额度计数能证明只额外获取一项，不能证明该项的名称合规。B1 影响发现能否进入审批，按阻断修复。A 对扫描范围和开销的判断不排除此故障。两方建议全部采纳，未调用外部评审模型。

### 复现和处置

在 R2/PL05-I2/i1 的副本核对 48 项 I1 输入后，只新增 tests/plugin_skill_names.rs（SHA-256 3d20997c4c887bded1412b51f75f238f07149c0e3a44cb0caaac50bab646ec38）。临时根只放原样本，用户根只放一个非法名称的空文件。额度为 2 时，换行和非 UTF-8 两例均报告 Root(1, Path)。额度为 1 时，两例错误地给出含 Selected 和 Incomplete(Entries) 的计划。刷新遇到含方向字符的隐藏名时原票仍可读，但错误地报告 Incomplete。原版两过三败，退出 101。原日志 sources/i1-failure.txt SHA-256 d787b9c7ba4b4c44cbf7df615b4e7f85797a58c578037e414949be60eaca829d。

I2 保持 D2 公开契约。收到每个非点名称后，先检查 UTF-8、禁用字符和同目录已见重复，再判额度，最后才保存合法的额度内名称。原五例全部通过。另测合法证据可降级，非法与重复必须硬拒绝。计数核实额外项未被打开、不保留、不读正文且不打开后续根。独立测试确认单次撤销使未决原生计划失效，以及叶目录扫描的实际读取量与报告字节数均仅为 SKILL.md。示例展示同文的用户根行被遮挡，只从项目胜者行绑定，并在准入时核实原代、名称与种类。

## 实现复评 PL05-I2

2026-12-26 UTC，Rust 定向运行起点 1d472fe360b9c91baa0ee7b6d497f41d7898fe57 加本节点内容，lane/gui 不变。R2/PL05-I2 的 request.txt 首尾 TEAK-7008 和 FIR-1438，共 548,850 字节、12,650 行。1–16 为依据、设计与旧版对照，17–31 为构建、样本和示例，32–51 为源码，52–64 为测试，65–67 为旧宿主及消费者，68–79 为脚本、输入清单及实测日志。运行 `python3 verify.py` 核对原件，在独立副本执行 `bash validate.sh` 复跑。另核对反向应用 sources/i1-to-i2.patch 后重建的 I1 工程，48 项原始输入及追加的五例测试均与实际失败副本相同。

| 归档项目 | SHA-256 |
| --- | --- |
| request.txt | 8dff50e99d7923be509e2360a4fddc4017ed33f8318f8d53e1015bc16ca318e1 |
| files.sha256 | 95538d2d79e16bb88be0619f7881daf85acb4f7bddfae16464b405e32fa02b29 |
| sources/i1-to-i2.patch | 2d602f411e69684c095ba170a0ea18ae0fac31c6e99f30e2fef50ebb82bf37c6 |
| i1-replay.sh | 0f25fa0c8d3461bea0bff17e62e4d5cbaca0ed767d7941db490b6d8d5afe020e |
| before.sha256 | e7cf315027004afa6ecdefcaca5ca7d88914e87d6c8b2f00f3e0f62020b40278 |
| main-inputs.sha256 | 073e83b8bc5ce5c4f6843d0c2890c04ab3bcb4bbbbcf2181177eaf1697aeab22 |
| replay.txt | ffe85aeb7c2afe06870c083c59a1f546e7220cfe6048445154f91a7dbdad47d2 |
| results.txt | 0839edaf6180d6fe5470c9cb2b92066924acdac1da3ea43d977174ad0eb186fd |
| main.txt | 30f86325ae304ca317f3b5ea0cf8257b04859f1fd25972c63c108d4d6ab113ef |
| peak.txt | 5a7ee1aa4ede10820bec9d2ffc880153225c9901e2e8292925e4379b718d86ee |
| self.md | b5b4f1e8aced2f8edb50f14f86339bf4aeb4745bc2b8e4eb543e840fa35b919e |

- **实测**　I2 正式代码复跑 D2 原示例及 21 项测试。隔离工程格式、全目标检查、严格 Clippy、111 项测试和 8 个示例成功。主仓插件定向格式、检查、严格 Clippy、126 项测试和 9 个示例成功。两者分别核对 49 和 50 项输入不变。64 份原生大正文更换与冲突测试单独实测进程最大驻留集 14,932 KiB，仅是该次调试构建观察。
- **Codex 自评**　11:55 UTC，作者 /root/plugin_resources，核对 79/79 块，五视角通过。B1 原始场景与刷新回归均已通过，未改公开契约，交由独立评审复核。宿主仍须防并发改写，管理并存计划和正文副本。未进行主仓全量、默认根推导、真实模型或四端产品验收。

| 实施复评 | UTC 时间 | 回执 SHA-256 |
| --- | --- | --- |
| Codex /root 集成通过 | 11:56:03–11:56:07 | e1b9cda67c96bdf224627f48250533c11e6443f6f63e25801cbc7b03e1c149ae |
| Codex 新独评 /root/skills_i2_a 通过 | 11:56:26–11:58:04 | 96e884fe8e2bc9fe747c6cc5d0531a3edff601c77d4597258dc81fae95861471 |
| Codex 新独评 /root/skills_i2_b 通过 | 11:56:31–11:58:17 | c81a6dc7edfbc483c5044577d48fbb98a9ea95d6ec221c06fb358f24cfbfa14c |

两名新独评都核验了同一卷 79 块，未中断。已枚举的超额项在判断额度之前检查，非法和重复拒绝，合法仅作为超额依据。组预检、审批、代次、按用途读取与释放保持原契约。两方确认阻断已关闭。

A 建议加叶目录打开次数与部分结果展示。现有字节、额外项打开计数与选择回归已经覆盖当前承诺，后续 PL05-R 接入默认根时补旁置资源打开轨迹和展示。B 指出累计相对路径也受系统长度约束，可能在配置深度内返回 I/O 拒绝，合乎遇错停止原则。后续 PL05-R 覆盖长路径并把目录重开从正文打开中单独统计。计数不含全部 procfs 和目录调用。服务入口、主动调用、真实会话、默认根和第二装配仍未验收。

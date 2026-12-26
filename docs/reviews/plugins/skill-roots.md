# PL05-R1 · 可逐根审核的默认 Skill 来源

[上游依据](../../baseline/plugins/skill-roots.md) · [接口](../../proposals/skill-roots.md) · [PL05](skills.md)

## 设计轮 PL05-R1-D1

2026-12-26 UTC，Rust 31cac9ac4293fa292fc57fcd2cac6a943d28f9d3，lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。R2/PL05-R1-D1 的 request.txt 首尾为 WALNUT-7162 和 TAMARIND-3586，共 495,187 字节、11,469 行。使用 `python3 verify.py` 核对 66 块及原件，在独立副本运行 `bash validate.sh` 复验。

| 归档项目 | SHA-256 |
| --- | --- |
| request.txt | 4e4369b4da8d73800e153af8b08b6bed1fd1840e832d41d9d2620eaf2133d54e |
| files.sha256 | b0871c8519439e82f045c0229651fbd291e234937b31c67e14ed6181c04203ab |
| before.sha256 | ee5c81c53694ae0620661f4641cfb1047bb77b8ad6654daaf7b621b0a08fb666 |
| results.txt | b736a0519155db20197fbd3863d01428994448b919339227d90bf87b9021a734 |
| self.md | 52c83bd1341e4ff496a7855ead835200069ff7301e4b530d9e7c8a4219a6a701 |

- **材料**　1–11 为基线、提案、设计依据与原文，12–27 为隔离配置、真实夹具及消费者，28–48 为源码和内部验证，49–62 为公开测试，63–66 为脚本、输入和实测。隔离工程沿用 PL05-I2 裁剪的 Cargo.toml、Cargo.lock 和 src/lib.rs。新增 skills/roots.rs、tests/plugin_skill_roots.rs、examples/plugin_skill_roots.rs。skills.rs 仅导出原型，skills/scan.rs 和 skills/tests.rs 仅补测试观察和断言。原有其他文件核对 Rust 基准。
- **实测**　早期无 Git 测试误以为临时目录祖先没有 .git，实测存在。改用 Linux /dev/shm 及祖先的只读目录项元数据，要求这些位置无 .git。工作树用本地标记夹具与宿主确认模拟。格式、全目标检查、严格 Clippy、125 项测试和 9 个示例全部通过。52 项输入前后相同。
- **Codex 自评**　12:11 UTC，设计作者 /root/plugin_resources，核对 66/66 块，五视角通过。当前宿主能分开授权元数据、边界和根读取，旧目录只提示。拒绝最后一根时扫描器未打开任何根。示例展示部分可用状态，接入 PL05 读取获准的项目规则。累计长路径遇系统限制失败关闭。旁置脚本未被打开，测试分别统计根、相对目录、文件路径及 procfs 打开。真实会话仍须串行管理权限、原清单关联及并发修改。

### D1 实际回执与结论

下表时间均为 2026-12-26 UTC。原件位于 R2/PL05-R1-D1。对象全行区间及摘要反查 D2 的 coverage.tsv 第 2–67 行 D1 列，决策对应 D1 提案“输入与可信边界”“逐根审批与使用”“错误与演进”。评审范围为 SDK，只有命令运行输出，没有产品界面或视觉输入。

| 实际身份与 UTC | 原件全行与 SHA-256 | 覆盖、判断 |
| --- | --- | --- |
| Codex 作者 /root/plugin_resources 12:11 | self.md 1–13，摘要见上表 | 五视角覆盖 66/66。确认反例后撤回初判，原测试环境限制影响可复验性。 |
| Codex /root 12:15:45 集成复核 | integration-review.md 1–2，1333c57e2feef27d75118d3f638d86f8e69e25cba649170c292d881508eb802b | 复核清单、基线、提案、根解析与重验、契约及示例和日志，局部通过。提示 home 重叠的解释问题。未复跑。 |
| Codex 补充 A /root/pl05_roots_d_a 12:15:56–12:17:25 | agent-a.md 1–25，dc55687fd8f5d0fcefca078903477901898677ef275337e9d723daadce99a177 | 66/66 五视角通过。实算块与输入清单，认可权限和覆盖设计，建议修正文档、重叠反馈及身份回归。 |
| Codex 补充 B /root/pl05_roots_d_b 12:16:02–12:17:47 | agent-b.md 1–29，89419c75ea66b812912fde54db8c6f59db65ffa47b5afe5f56391dbe91351928 | 66/66 五视角通过。实算摘要与补丁对应，提示来源下标、同址多角色及标记异常。两名补充者未跑 Cargo，不代替指定评审。 |
| DeepSeek MCP 01 12:17:10–12:19:21 | mcp/request-01-deepseek.md 1–23，e9a69f2c08ab6a190c933db3c165e50559b9852e210791ff7fb74a64ae2e10e8 | 66/66 五视角明确通过。认可范围、信任、唯一发布、受限读取与示例，要求区分真实授权与模拟，建议扩充边界、错误链与文档。 |
| Kimi MCP 01 12:17:10–12:22:51 | mcp/request-01-kimi.md 1–38，20ec52bd1ec6f7b2daeb7a073a67e32b4ac8caedb6b89d3e39fd5caba0e89c49 | 66/66 五视角未通过。认可产品、架构与 Rust 主体，测试可复验性 B1 阻断。建议改冻结检查、权限和标记边界、拒绝和取消演示。两外部方均仅阅卷，未复跑。 |

Codex 补充 A、B 依据同一原卷。两外部请求按 mcp/index.md 第 1–8 行（2ea9645de6fba45795e9685ed93b592d0f080d4f2a77bf52aaeb32919b1e12ea）复原。mcp/request-01.start 第 1 行 8309ce94233dd937dcee6eaf49eee1956eb04aa14125a07f5260f1760151374b。mcp/request-01.prefix 第 1–2 行 d512a019a560f9b895262ea8e853cb514218cdf4de56afbd5bf5e80d6ea1ce81 后接原卷、换行和“正文结束 BIRCH-1758”，尾部无换行。实算共同请求 fee6ef9ba6b32052a572b4a657b0a04ee2460c7cdbf8728284fe74e0de4d818b，内外校验词齐。D1 **未通过**，其结论不能进入实施。

### D1 意见与 D2 处置

| 编号与提出方 | 证据、取舍、复验与责任 |
| --- | --- |
| B1 Kimi 阻断、A 和 B 提醒 | 采纳。临时目录和 /dev/shm 都将祖先状态交给宿主。按 D2 第 29 块补丁改 D1 副本夹具，运行 `cargo test --frozen --test plugin_skill_roots non_git_uses_cwd_only_unless_the_host_supplies_a_boundary`，第 33 块见 Git(Directory) 与 Cwd 冲突、退出 101。保留真实 openat2 和 statat，私有映射重建全部祖先，不需共享目录或挂载。第 11 块 155–204、239–245、378–425 及 12 块全行覆盖无边界、/、突然插入、拒绝与链接化。第 17 块 33–166 另验公开路径，实跑父目录故意带标记。修复待同版复审。 |
| R1.M1 A、B、DeepSeek、Kimi | 采纳。第 11 块 129–204 复核标记类型、设备、inode、ctime 和大小。大小用于识别时钟粒度粗时的变长写入，不读取内容。第 17 块 679–755 新增同型替换、改写、硬链接、FIFO、明确界限不查、非 UTF-8 和多配置顺序。第 31、35 块是增测记录，本机原实现也通过，未声称复现同时间戳缺陷。 |
| R1.M2 集成、A、B、DeepSeek | 采纳。第 2 块 R1.1–R1.3、第 10 块首注与第 11 块 1–113 解释明示与推导、角色、错误来源及重叠恢复。第 17 块 611–678 验证旧目录与上层合法根、Configured 或 Temporary 同址时分别需要 Legacy、Read。cwd 与 home 相同拒绝重叠，不按空清单处理。迁移只指本层，保留原目录。第 34 块为旧提示和 cause 的失败。 |
| R1.M3 B、Kimi | 采纳。第 18 块 93–198 先拒末根、再显式批准、取消刷新并核对旧代，来源序号 0 与实际根 2 同时说明。第 16 块末项直接统计拒绝前零扫描。第 19–22 块下游独立工程两种配置逐项核准并实际撤销。第 30 块 E0502 促使消费者自持代次副本。 |
| R1.M4 Kimi | 采纳。第 23–26 块将启动前和退出后都与冻结清单核对。脚本不生成基线，第 32 块实改副本一行即拒绝，退出 1，原件不变。按定向要求执行 D2 全部 validate.sh，另核验上层误引拒绝。未复跑无关目标。 |
| R1.L1 四方与集成 | 保留明确前提。元数据不能证明 Git 身份、别名、整盘原子性或撤权一致。真实会话、平台配置、独立认证、宿主串行化、用途与模型输入、重启及跨端、第二种装配和联合发布由 PL04-C、PL01-R2c 及产品接入时验证。PL05-R2 负责来源等价、禁用、扩展及持久格式，另验历史兼容。未关闭 J12/J25。 |

## 设计复审 PL05-R1-D2

R2/PL05-R1-D2，Rust 和 lane/gui 比较点同 D1。2026-12-26 12:31 UTC，Codex 作者 /root/plugin_resources 已先自评。第 1–4 块为依据与提案，第 5–16 块为独立 SDK 构建、夹具及直接依赖，第 17–22 块为契约、示例和独立消费者，第 23–28 块为脚本、清单和实跑，第 29–35 块为反例及补证，第 36 块为双向位置表。完整对象路径、行区间和文件摘要见 coverage.tsv 第 1–81 行。D1 旧补丁退出，新版受影响对象整件重交。仅沿用同摘要、同区间、相同调用约定的基础依赖与无改动背景，适用性须交两方复核。

| 对象 | SHA-256 |
| --- | --- |
| request.txt 1–5091，227237 字节，HAZEL-0527 至 ELM-4219 | 2398b04b506efd1c55efeb61ca143fe7d32fae29df1eaff52e864163b327b685 |
| files.sha256 1–36 | fdfc97b39df637324e7aa813118832514c7b13b7b051654c833c2a6dc666ec1f |
| coverage.tsv 1–81 | 233ca54755aeb877c2daac64a3ff13176056e430a71ad20cadcb77db3bcd6238 |
| before.sha256 1–58 | ccfb2ab1327ee500f6055feda8b93df23343bd91a2275d1d5a82a098559c261a |
| results.txt 1–118 | 16942706bac41269f32fb754d4ff0eb07e1f1c676d8c791eba4c27c041445457 |
| self.md 1–23 | 0d094f8908155faa22ee0a752f88e0531b80a7402080377ccca70a381226466e |

R1.1 取舍见提案 7–15 行及第 11 块 114–377。R1.2 见 17–31 行及第 10–16、18、22 块。R1.3 见 33–37 行及第 11、17 块。R1.4 见 39–45 行及第 12、18–26 块。自评覆盖 36/36，五视角通过，仅限此隔离原型。运行 `python3 verify.py` 核清单与原件，在独立副本执行 `python3 run.py`。定向检查与严格 Clippy、11 项内部、18 项公开测试、项目示例与两配置消费者成功。反例 E0432 符合预期，58 项冻结输入前后相同。D2 待独立并行 MCP 复审，当前仍未通过。尚未进入正式实现。

### D2 实际回执与设计结论

2026-12-26 UTC，R2/PL05-R1-D2/mcp。第 01 次两方同于 12:32:42 发出。request-01.start 第 1 行摘要 154efa2766778d4f4650a68b518f0a1717382b0cd1fbecb42171bbe338034719。request-01.prefix 第 1–2 行 d518280aadaae16ea545c56c3ff63535986b809d5397dc0bed16d7b168039e4a，按 D1 相同拼接规则以 D2 原卷实算 cb21fce3f7d60a3c50a7501507e808369e9a5dca8cb105bc342ce5e86ee6b716。内外校验词齐，无 UI，未提供视觉材料。外部评审只读卷，均未独立运行命令。

| 评审身份与原件 | 对象与五视角结论 |
| --- | --- |
| DeepSeek MCP，12:35:03 返回，request-01-deepseek.md 1–22，2673dfc61bfbef0a26b9de2b8b97036a794bf6e662450372df225f1c0decb807 | 明确通过。全卷 1–36 无截断，同摘要同约定可沿用，需核实 D1 原件。产品覆盖迁移、部分启动和撤权。架构与 API 守住可信界限、逐根审批和统一额度。Rust 读取、复核和失败关闭成立。测试覆盖标记变化、取消和压制。外部消费者展示两类根和旧票。 |
| Kimi MCP，12:36:07 返回，request-01-kimi.md 1–20，18347e7a8ae1d1d7d9e82b7868809f95855ab7f911811af68aed9d6cd076c3d8 | 明确通过 Linux 受信 SDK 黑盒范围。全卷 1–36，未重新看未重交依赖，核对原件后可沿用。产品认可拒绝不抬升下级、只提示、刷新失败保旧。整体和局部架构认可宿主职责、顺序及报告映射。Rust 安全性仍以宿主保持映射为前提。测试缺全套旧回归。外部消费者足以验证原型。 |

2026-12-26 12:38 UTC 核对两卷原件、清单与 coverage.tsv 全行。D1 66 项中 44 项前后原字节摘要和完整区间逐项相同，21 项整件重交，旧补丁退出，另 14 项新增及映射表本身。两方 D1 已读 66 项，含 Catalog、Staging、Grant、实例和装配，均未就其依赖边界提出阻断，D1 的 B1 仅关涉第 59 块无标记测试，该对象已整件重交。D2 未改变沿用对象的输入、调用或授权条件。无需沿用 D1 整轮结论。D1 的反例、D2 的隔离验证与逐根授权、依赖行为一并核实，B1 经复审关闭。设计轮三方通过，限已审范围，可进入实施。

- R1.D2.1 采纳 DeepSeek 的长度澄清。4095 约束绝对路径总字节。单组件和逐目录查找受实际文件系统限制，不能为预检探测未授权目录或硬编码组件字节上限。沿用原 Metadata 或 Discovery 失败语义，正式文档和测试明确。
- R1.D2.2 采纳继承规则的空间提醒。SD-R2 仍属提案，其 R 指根数。当前队列按目录复制规则引用，有界也须单算相应开销。正式文档说明，扫描器结构按 QUALITY-01 Q5 独立回查。
- R1.D2.3 采纳补证。实施轮覆盖复核时 Inspect、Legacy 拒绝与多个必需临时根共用额度。合并验证零扫描、取消和旧票，不替换 D2 契约断言。
- R1.D2.4 Kimi 的旧回归、第二装配及完整命令建议按影响区分。PL05 原有装配边界未变，既有结果保留为历史证据，不计为本版执行。实施轮跑受影响的 Skill、独立消费者与公开示例，模块汇合再跑其余装配。原型重复标记检查只留最后一次输出，不补造早期日志。实施轮记录实际定向命令、基线拒绝和完整输出。第二种装配及真实环境验证继续由 R1.L1 所列责任方交付。

## 实施轮 PL05-R1-I1

2026-12-26 12:43 UTC，Codex 作者 /root/plugin_resources。Rust 比较点 c4262a92ba31d8d09776706d74b611d8ed4ce11f，上游 lane/gui 仍为 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。[正式设计](../../design/plugins/07-skill-roots.md)与主仓源码逐个比对独立构建，R2/PL05-R1-I1 保存实际材料。D2 契约测试前 755 行、示例与下游保持字节一致。作者先行自评，同版独立复核见下。

| 原件和全行 | SHA-256 |
| --- | --- |
| request.txt 1–9228，381258 字节，ALDER-7708 至 LARCH-3606 | 4faa42b99412d1b267615be9f091e42657eca1bd8b9bb1898d4ae77f5394b821 |
| files.sha256 1–63 | 53565b1b7869f77453af94641ada2f7ab49a791ee890572122aca0126278d530 |
| coverage.tsv 1–79 | 68b52ef04d4e46f215d1976731b531edefb6bdca63611c5714c154c7d8b3e824 |
| before.sha256 1–59 | 50f782e6c853fc99d4a6432c13ac67cbd608f36e3d253bdfec10e861d7e4a5ab |
| results.txt 1–176 | 3532f4309d17b0aea507bc91e2797aae36128a52923899129e81cc8b416be0fa |
| workspace.log 1–35 | f10f9b9eebc59b40ae32f3487ff9e15cf1c6710ac978a25f9c93a98db17d8444 |
| self.md 1–21 | 660beaafc2cf6f8f875d9b17f94bfd3af508a08ce0cf0a77e727815e11702cb3 |

全卷第 1–5 块为依据和设计，第 6–35 块为 SDK 配置、样本及全部源码，第 36–41 块为六组公开测试，第 42–46 块为示例和独立工程，第 47–62 块为运行、故障、证据和校验脚本。第 63 块 coverage.tsv 列第 1–62 块的主仓路径、完整行区间、D2 对照与摘要，另标 16 项未执行的旧旁支，仅做格式检查。逐项反查以文件清单和表内块号为准。自评覆盖 63/63，无产品 UI。

| 取舍和对应风险 | 实现与实证 |
| --- | --- |
| I1.1 公开用法与权限 | 第 3 块 7–16 行，第 18–24、27、29、31–35、42–46 块。第 54 块为原入口缺失。保留既有目录、装配与失效链，主仓及隔离实例可预览。独立工程在两种配置分开核准并验证撤权失效。 |
| I1.2 边界探测 | 第 3 块 18–24 行，第 25–27 块。只持有每层定长观察，替代原型逐层复制所有前缀。无 Git 时仍须在使用前重验全部祖先。真实路径无链接打开，私有测试夹具不泄露到 API。 |
| I1.3 审批、恢复和上限 | 第 3 块 26–34 行，第 25–31、39 块。R1.D2.1 与 R1.D2.3 在第 39 块 757–835 行补多必需根、长组件和重试，第 30 块末项补复核 Inspect、Legacy 被拒仍零打开。R1.D2.2 记录规则引用成本，保留 Q5 独立回查。 |
| I1.4 真实隔离与夹具修正 | 第 3 块 36–40 行，第 37 块 170–206 行，第 54–60 块。旧夹具因临时目录过长在创建 Unix 套接字前失败。改用 PL05 已要求的 procfs 在原目录创建同一套接字，保留原路径扫描、清理和断言。长路径原故障与最终成功清单仅此项不同。 |

R1.D2.4 的定向实跑覆盖 Linux x86_64、Rust 1.100.1。独立工程格式、check、严格 Clippy、11 项内部和 50 项公开 Skill 测试、示例与下游成功。反例误引上层退出 101，改动副本被冻结清单拒绝，59 项输入未变。主仓单独运行同一示例成功。实测入口详见第 55 块。已清理本节点 D1 和 I1 的可再生构建目录，按 `python3 verify.py` 和清单逐件复核通过。其余旧装配回归及 Dryer、Crapper、Mutator 留模块汇合，不推算本版覆盖率、CRAP 或变异结果。R1.L1 继续开放。

### I1 汇合

Codex 自评、DeepSeek、Kimi 对 63 块完整材料均明确通过，限定 Linux 受信嵌入式 SDK。已用 files.sha256 和 coverage.tsv 逐件核对送审副本及主仓映射。DeepSeek 确认审批先于扫描、撤权和保留旧代的语义，Kimi 确认共享限额、Git 信任和消费者边界。两方均复核了原套接字失败与修正。扫描仍走原路径，最终断言仍是 Unsafe。采纳 Kimi 对路径长度证据的建议，在长目录集成时记录实际字节数。拒绝给所有环境加“直接绑定必失败”断言，短临时目录本来允许绑定。保留 DeepSeek 提出的真实宿主授权、并发策略、物理别名和内存预算实测。未改旁支、四端和其余产品验收不继承此结论。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
4faa42b99412d1b267615be9f091e42657eca1bd8b9bb1898d4ae77f5394b821 PL05-R1-I1/request.txt
660beaafc2cf6f8f875d9b17f94bfd3af508a08ce0cf0a77e727815e11702cb3 PL05-R1-I1/self.md
41e4ea7509a747ac239aae27c5af44a4e0ac3737937597255bc65b71b677e26b PL05-R1-I1/mcp/request-01-deepseek.md
   2026-12-26 12:43:56 UTC -> 2026-12-26 12:45:04 UTC returned 3aa27b8ca35affa2df5f711bb43935ec61ebf06e9693c64535787587abb58e21
1be853a6f670500cca683f05b5b89ea61c7cc593490b16e1af5489b2c66d3c67 PL05-R1-I1/mcp/request-01-kimi.md
   2026-12-26 12:43:56 UTC -> 2026-12-26 12:47:03 UTC returned 3aa27b8ca35affa2df5f711bb43935ec61ebf06e9693c64535787587abb58e21
```

### R8 分轮独立补审与质量复查

两名设计评审员分别核实 PL05-R1-D2 的 R1.1–4。两名不同的实施评审员核对 PL05-R1-I1 的 I1.1–4 全卷 63 件，按实际复核时间登记，均明确限定通过。重算旧套接字夹具、消费材料与 755 行原契约的一致性。16 个非执行旁支仍不在本次实施结论内。复跑所需完整隔离项目保留，临时构建缓存可重建。权限属于受信宿主，尚无跨进程和完整产品终审结论。

按实施补评追查缺失的质量数据。PL05-Q1 复制 I1 的 59 项输入，前后核实相同。首次校验发现两份原始脚本未复制，补齐后才开始。使用 Rust 1.100.1、LLVM 23.1.5 的覆盖率插桩对 11 项内部与 50 项公开 Skill 用例取证。复用 QUALITY-01 的固定工具版本，离线运行。初始文件计数把目录算成文件，解析前断言已纠正。六个功能源文件排除独立测试与专用夹具，识别 67 个函数，其中一个内联测试。Dryer 检查 52 项，阈值 0.8 无候选。Crapper 取 LLVM 实测行覆盖，roots 和 roots/boundary 最高 CRAP 为 8。仍有八个既有函数未达标。

| 待修订范围 | 实测 CRAP |
| --- | --- |
| scan 的 tree、run、parse、read、ignore | 44.2018、24.0014、19.0164、16.2109、13.1111 |
| fingerprint 的 selection | 19 |
| Library 的 discover、load | 11、11 |

Mutator 在六个文件中列出 187 个候选。仅对当前根规则挑选其中 12 个做定向验证，10 个能检出。第 36 个（零起算）把恰好 60 个附加根视为超限，第 58 个允许无 Git 时在非项目层额外探测旧目录。原测试均漏检。隔离原型补齐两组边界断言，对应变异分别报 TooMany 和 Changed(1)，还原后两项通过。PL05-Q1 暂不改主仓行为和用例。后续先重新评审附加根与无 Git 约束，保留现有快照、优先级、扫描次序、额度、撤权和旧代语义，再处理上述质量风险。没有将当前模块整体标为通过。

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
d14e8542c5f5e9654809214517b3f9f10701cdc56fd2fdda90c4e6bcc2b18989  PL05-R1-D2/design-a.md
8ee417d2893189791ddb99f9824d630e9b3c469a07cb3a2b7222fd75d4f622f9  PL05-R1-D2/design-b.md
```

独立 Codex 实施评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
8f2fca3b289825bef17872c0029857f428ee6d1d79937c5b1956f53f6ef847ac  PL05-R1-I1/implementation-a.md
e823f39b6bd358d409fe10556db6b47ccefae867179c9b587711f4bf27fda48a  PL05-R1-I1/implementation-b.md
```

PL05-Q1 质量复查清单（各原件相对该目录）。

```text
50f782e6c853fc99d4a6432c13ac67cbd608f36e3d253bdfec10e861d7e4a5ab  before.sha256
5e022ab022812718a9aa5ef4a4645c25388cebfa0fa9264bca1db31b06700245  coverage.sh
c371247dcb8ef7b52a270135952b1f646762b4c11dd7ad36b9e60672f0104bbd  results.txt
3211857766e0d557aa6f2e881949888865622ad61ee2851eaa95596469894021  quality/run.py
953fdd3b8135c62491b07327dad5106bcace2cb526f3196024026a31924b0b1a  quality/isolated.sh
085f6fd0cdc02a3f2d1c40b47167a96cadd7faceb7f6594862bc289281e9beb2  quality/DOWNLOADS.sha256
5a7e446fb99d386ffe6805f4db207b751d53d85d1b5acd22de7391f809179b0b  quality/coverage/lcov.info
b2fc439dd2dcecd2a0b638f2b604c548e89944598bc1f91fa7387d3c0b21b90e  quality/.metrics/complexity.tsv
d4096cccbc2108ff3f8dca9d20dbc6ebf313423ad28abf5b50a196ce923a91d5  quality/.metrics/dry.edn
d036e30b2542d604647025516ebd9a37d9032a2ebbbbae51a6c1cca1274f711f  quality/.metrics/crap.edn
f8b6f074c9df4651e27d5ffcb49c19b48dac23612fd88b412d7966d9005cf978  quality/mut.jsonl
97d39e3d2ef24fbe7ed9aecb76e86e0bdbc7f53a17d85992fad95015385ccd79  mutate.py
46adf2dc6e7ba4b9476235a38aacef9b193090763c0300b0772f9a68a3824805  mutations.txt
fbd1006bb622d5b74a79f5fcb34363f4ed8a14d2009848132504e6af18323a08  proposal.diff
4a2c74be0466b1cd1c6e589e059832b5a60ccdbac39eabffe85003ffb1942b31  paired.py
1cce575977d2b21893ea12a20602d2b196255e75ae077f5420ea4e56d6b8308a  paired.txt
bb8ee5705fd2640931142e324c65296ce85094a2d93bdb851cc27c1a52c1b1ea  paired-green.txt
```

## PL05-R1-I2 · 长路径反例的实施补证

[QA02 B2.7](../system/build-isolation.md) 重开长路径套接字夹具的构建归属。53 个输入仅一份测试文件不同，逆向应用原补丁还原旧版。两组独立空目录及对应新编库和测试程序经路径与摘要核对。本轮只运行受影响用例。183 与 182 字节的前缀均超限。旧版在 bind 阶段报 SUN_LEN，新版通过保持打开的目录描述符缩短创建路径，随后在完整原路径执行扫描、断言拒绝特殊文件并删除。

作者及独立 A、B 同意限定补证。生产代码的拒绝策略未放宽。9 件外卷及 63 段内卷可核对，16 个仅列清单的旁支不作通读声明。独立评审核对记录，未直接重建二进制。采纳限制，依赖 Linux 与正常 procfs，固定脚本不可直接用于任意用户工程。未追认历史构建、其他测试、示例或跨端装配。受[送审限制](../../STATUS.md#r2-恢复位置)，补卷未发 DeepSeek 和 Kimi，未通过。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
1e0048a01cc8efa361c64fc0e8fbf230016c3695b3477556267791961a35bff1 PL05-R1-I2/request.txt
e63b1989d82a92766d53abbad1b332a848580e581a60e619e6ea5a9a79ccd7b5 PL05-R1-I2/inputs.txt
8685901d2f70552f7c5abd614c8e20679feac7372ea905cf0dc1f25477dd6101 PL05-R1-I2/self.md
7ec36835f4087b5405ecd54c0358f01333306673199d070fa3505f5a9481a0e2 PL05-R1-I2/implementation-a.md
0f46e5d5d119aad63f169f8c7b303a0e0245de1d226d8d9709063e065814c052 PL05-R1-I2/implementation-b.md
```

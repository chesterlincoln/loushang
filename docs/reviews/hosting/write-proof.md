# HOST08 · 预期输出与写后现场

[依据](../../baseline/hosting/write-proof.md) · [契约和 WP1–WP5](../../proposals/write-proof.md) · 整改 W-03

## HOST08-D1 · 补审后未通过

R2 · F08 · P06.1。Rust `31cac9ac4293fa292fc57fcd2cac6a943d28f9d3`，lane/gui 文档 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。独立材料在工作区外 `R2/HOST08-D1/`。正式源码和消费者未改。W-01 私有状态防护仍缺，W-02 的已有协作写入机制须在前置落实后复验。按依赖关系仅准备隔离设计与证据，不放行正式实现。

### 同版材料和回执

送审单卷 149,375 字节、3,487 行，B01–B27。source 下的 Coding 取自 src/production/coding.rs 全文，git-write.rs 为 src/hosting/workspace/git.rs 第 98–129 行。tasks.md 摘录 docs/remediation/04-hosting.md 第 1–35 行、05-production.md 第 35–48 行、03-harness.md 第 59–63 行。其余摘编与部署边界见卷首。送审内容不含自评。未修改的依赖和旧版复现文件另列 49 项，未作逐包历史覆盖。

| 归档 | SHA-256 |
| --- | --- |
| request.txt | `ac0da43854ee6afe9a8c4ff1d419d423061a6dfaa43084ee4bfb3176a75fd96e` |
| files.sha256 | `bd5ab0051bfd1f2bb99d55cc47451bb17807403e9c1bd85851e3a7a6a834f4fe` |
| ranges.txt | `a8b1439f31898d50b32743529ba186f9d2bf03b33b9727eebf485f8e4b065193` |
| extra.sha256 | `8e5a5d47dc50c7d160fcc6b1b965acd9a0d45d274ee44181e924ace00dbe9c03` |
| self.md | `d992f8f4c5ba9bd6932e7595c157f24b1dc67dabc2ffef2747fe6d151d4c92bc` |
| evidence/baseline.log | `58b7da596d784da52e3eaa0574481e5d63fc70d82089e9dd5d5d594dd3981323` |
| evidence/prototype.log | `fe8250e6eca4582b2996e9dbdba0dedf3bedcf1fde944d413b191146822cf94f` |
| evidence/negative.log | `0a22fe5a8e3943a2dac77ed4cdeda4f0d3672a35ed166de89c8f1f1f7cd24c0e` |

| 参与者 | 同版范围与处理 |
| --- | --- |
| Codex 作者 /root/write_proof | 2026-12-26 UTC 至 12:24，B01–B27 全区间，WP1–WP5。五视角和安全、运行、维护见 self.md。独立设计范围通过。正式实现应共用指纹行编码并检查最大内存与锁等待。上层改版证据不得沿用旧后读结果。无产品 UI 改动 |
| 集成 Codex | 核对输出算法、方案、原版 diff 和两个回执，结论仅限单目标现有文件 |
| DeepSeek MCP | B01–B27 全区间通过。关注硬链接后状态分类和持久结算 |
| Kimi MCP | B01–B27 全区间通过。要求补边界证据并在真实消费者中排除后读污染 |

### 实际复验

- Linux x86_64，Rust 1.100.1。baseline 和 prototype 独立构建，前者由上述 Rust 提交导出 src/hosting、tests/workspace_identity.rs 和 tests/workspace_edit.rs。共用 Hosting 独立构建清单、锁及仅导出 hosting 的入口。运行 `bash baseline.sh`。原版两个反例按观察断言通过，另有 13 项身份测试与 6 项内部回归。state2 合成文件进入清单和预览。目标、其他输入与脚本三项屏障干预均使后读偏离写后对照，且后读与新检查计划一致。
- 原版对第一批新接口断言编译退出 101，缺少对应 API。简化屏障后原型首批五项通过，再补 Busy、内部故障和负对照。最后统一旧版检查脚本、去掉多余屏障并逐文件核对独立副本权限，重跑全部三组。运行 `bash run.sh` 通过格式、全目标编译检查、严格 Clippy，定向 79 项通过，含 6 项公开新契约、46 项内部工作区、14 项精准编辑、13 项身份。示例 write_proof 实跑退出 0。
- 运行 `bash negative.sh`，在另一个副本把预期换成后读，提交后返回前改另一输入，测试退出 101。复原代码并删掉示例的外部变更，示例退出 1。两项均查实对应失败原因。没有用负对照冒充交付通过。
- 以上用临时文件和独立副本验证 Hosting。未运行正式工程全面回归、真实项目复测、真实审批、Coding 投影或四端，无虚假 Verified 复现实证。C-04、H-07、W-04 和 W-05 待联调。未对全部旧节点重新评审。

### 逐项定位

决策 WP1–WP5 对应 B02 第 35–43 行。WP1 关联 B09、B16–B18 与 B20、B22，WP2 关联 B16–B23，WP3 关联 B10–B12、B17–B19、B22 与 B25–B27，WP4 关联 B09、B17–B19 与 B22–B27，WP5 关联 B01–B12 和 B20–B21。B13–B15 是共同构建条件。下表编号及完整行段适用于上方回执范围，各方未回执项均待审。

已逐项比对归档的 `HOST08-D1/ranges.txt` 与 `HOST08-D1/files.sha256`。B01–B27 的路径、全部行区间与原件摘要按相同编号对应。

### 首次汇合记录

初次作者、DeepSeek 与 Kimi 对 B01–B27 的独立设计给出通过。集成核对未承担独立复审。按现行五份结论要求重开，初次判断仅作历史记录。本次无产品 UI 变更。

- WP1–WP4 采纳安装后干预、硬链接、权限、重挂、非法文本与证据不可用的进一步复验要求，正式实现前统一确认已知现场改变与不能读出现场的区别。原版 workspace.rs 第 542 行已经使用 plan.preview 作为 diff，隔离版沿用同一来源，不涉及此处语义变更。保留原审批材料的密级，正式设计再核对 Debug 的暴露面。
- WP5 与正式执行保持待验。W-01 尚缺，W-02 需在可信范围上验证。C-04 和 H-07 需重接消费端，以原批准和输出凭据独立核验，后读无权成为本次写入依据。现有反例不能证明 Coding 已实际误签。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
ac0da43854ee6afe9a8c4ff1d419d423061a6dfaa43084ee4bfb3176a75fd96e HOST08-D1/request.txt
d992f8f4c5ba9bd6932e7595c157f24b1dc67dabc2ffef2747fe6d151d4c92bc HOST08-D1/self.md
daf700e90b9dd9ec526012773ae72408329c8c81c57c871158db5b68fe9b8141 HOST08-D1/mcp/request-01-deepseek.md
   2026-12-26 12:25:34 UTC -> 2026-12-26 12:26:42 UTC returned 3a4ef65de4f5255504a845e3ccc7cfebfb566ac8e551d93fc02d627f5febc0c7
499d45202b056fb3776cd9084b78e667ce7c4380da84a26b0d923bcd2a02eab8 HOST08-D1/mcp/request-01-kimi.md
   2026-12-26 12:25:34 UTC -> 2026-12-26 12:28:21 UTC returned 3a4ef65de4f5255504a845e3ccc7cfebfb566ac8e551d93fc02d627f5febc0c7
```

### D1 独立补审与分歧

2026-12-26 UTC，首尾 Birch625、Cedar861。两人均独立新建，未继承对话，声明未参与原设计、实现、测试、示例或修复，未见其他意见。均核对卷首尾、各块摘要和全部行，覆盖上表 B01–B27 与 WP1–WP5，静态审阅，未实跑。

| 身份与 UTC | 原件与 SHA-256 | 五视角判断 |
| --- | --- | --- |
| A，/root/design_a5，13:31:04–13:34:31 | `HOST08-D1/design-a.md`，`b6afd6ebee994b381881ebac52560717578d871a92b7ccba4d006714fc07d0a8` | 未通过。任务归因和职责合理，A1 已知多链接被混入读取失败，A2 缺独立消费、配置替换和误引反证。建议集中行编码、细查负例和示例的已写提示 |
| B，/root/design_b5，13:37:03–13:38:04 | `HOST08-D1/design-b.md`，`19f72145dddbe57edddad9a50782952b20613a3425dd9fbba14b39f1624cc266` | 未通过。认可预期与实况分离、单次提交。B1、B2 同样指出分类和独立使用。B3 重复编码及敏感数据，B4 写后读取失败反馈，均为改进 |

D1 分类问题在两份外部意见中属于边界改进。复现表明其违反 WP4 的已知不符分类，影响操作者决定是处理冲突还是核实读失败。原 SDK 内的示例也不能证实独立工程换配置及误引拒绝。采纳 A1/B1、A2/B2 为设计阻断。D1 保持未通过，修订后按新版完整复审。

## HOST08-D2 · 独立设计未通过

同日 UTC 13:47:58 封卷。R2/HOST08-D2，首尾 Iris267、Elm702，165818 字节，3921 行。Rust 1ad127e76312b81039b3e09a4549603769bc00b3 与上述基准的 Hosting、Coding 源一致，lane/gui 同版。仅在独立副本验证，未改正式源。

| 文件 | SHA-256 |
| --- | --- |
| request.txt | `e7d1950cab3ff62dfc9f471d9ef821b538e36e85eaaa9a2254c78705b19017b1` |
| files.sha256 | `4145dc5f2400865d29b3f3bc232597bcc0aaf07d3e2f46bd218911269270bcb8` |
| ranges.txt | `9eeedfb36a52e04e8b1c37c4566166f06689edc3e2ed556f4111d405059d7182` |
| mapping.txt | `cfec4aa94e414bd23172c56362431c9ac59fe4ea2ca1fc4ce59bed2d0db81441` |
| extra.sha256 | `f8b843b9ce7bca7520cf266014b46cb2722fa5829cfb33e5a927611fe3662f68` |
| self.md | `6262ee679e3e99a65947a6b2a4ea5f265f35ac597b1a1691b61bd283b37bb320` |

### 问题、修订与复验

- W8-1（A1、B1、外部两方的分类意见）。先在 D1 仅加入 D2 B18 两个 structural_ 测试，B35–B37 对应原投影、命令和退出 101。额外链接、权限改变伴随无效文本均得到 Unavailable(Denied)，期望 Stale。D2 B18 L70–149 先核对结构，再限量读取并复核结构。原父目录条目只能否决。保留单链接但移走原名、换成同文新对象、取样前和取样时增加链接均可识别。B18 L182–329、B19 L264–323 核对 Stale、PermissionDenied、Io、无效编码、NUL、Limit、实际发布、同步未知与锁释放。普通读仍拒绝多链接。初编拼错 Errno::ACCESS，见 extra 中 evidence/build.log，修正后已编译实跑。
- W8-2（A2、B2）。B13–B15 缩小依赖，B23、B28–B34 以干净下游只调公开入口。同一二进制分别授权两个和三个输入，从拒绝旧计划至重新准入、另批、写入、后读失效、逐文件核实和释放，两次退出 0。误引 production 首次同时触发 E0753、E0432，不单独采信。调整到文件文档之后，仅复验该负例，退出 101 且唯一错误 E0432 在 src/main.rs:2:15。
- W8-3（A 与 B3、外部兼容和保密意见）。B17 与 B18 共用编码，B16、B18 对 Plan 与 Projected 的 Debug 脱敏，B22 L269–283 证明旧 Written.diff 仍用原展示。B17 对不能确认结果的替换错误按 Unknown 保守处理，B18 L322–329 是归类单测，真正系统故障仍待实现轮。B26–B27 在副本把预期换为后读、忽略多链接、删除示例干预，分别核对指定断言和退出 101、101、1。
- W8-4（A、B4、外部示例意见）。B23 先确认已写入，分类提示提交未知、证据过期、暂时无法取证和现场读失败。B31–B32 实跑示例 0，写后移走文件的下游退出 1，明确保留写入、停止重写。窗口内结构冲突、读错与提交未知由 B18–B19 确定性注入，未把内部钩子开放为公共能力。B22 的公开屏障覆盖回执后至现场对比，未声称控制真实外部写者的所有交错。
- W8-5（前置及职责）。B01–B12 的原版反例未变。脚本与输入关系未重测为真实命令。W-01、W-02 及 C-04、H-07 均保持开放，归属 Hosting、Coding 与 Harness 各正式节点。现场迁移、跨会话授权、最终竞争、阻塞与内存、真实持久恢复和产品端反馈需在相应节点实测。当前无产品 UI 结论。

D2 运行 `bash run.sh`、`bash client.sh`、`bash negative.sh`、`bash import.sh`，定向格式和 Clippy、12 项内部、7 项公开契约通过。基准 B10–B12 仅保留既有证据。未重复执行历史组、全仓或产品检查。未运行独立质量工具组。

### 同版范围与回执

B02 L47–51 为 WP1–WP5。WP1 对应 B09、B16–B18、B20 与 B22。WP2 对应 B16–B23。WP3、WP4 对应 B09–B12、B17–B27、B31–B32、B35–B37。WP5 对应 B01–B16、B22–B34。mapping.txt 逐件给出 D1–D2 行区间、摘要和变化，其中 B03–B12、B15、B20、B21 字节未变，未沿用前版结论。B29 记录两处重复行的完整关系，consumer/src/main.rs L1–117 同 B23，consumer/Cargo.lock L1–489 依次同 B14 L1–243、B30 L1–9、B14 L244–480。两份完整文件及其摘要亦列于 extra.sha256。

作者 /root/write_proof 的 self.md 覆盖 B01–B37 全区间、两份映射文件及跨块关系，按五视角同意限定设计。另四份意见见下。本节点未通过，禁止据此启动正式实现。

已逐项比对归档的 `HOST08-D2/ranges.txt` 与 `HOST08-D2/files.sha256`。B01–B37 的路径、全部行区间与原件摘要按相同编号对应。

### D2 评审汇合

2026-12-26 UTC。两名独立 Codex 均声明新建隔离、未参与研发及未见他方意见。以下各方均按五视角覆盖 D2 B01–B37 所有声明区间、B29 两项映射和 WP1–WP5，静态核阅原型、脚本与证据，未代替实跑。外部两方同次完整请求摘要为 `7e321f90b2a5e40f647c676b9bb173b258a946a822cdc8d500687f6ebd6a8f3f`，含外层说明和结束标识，见 mcp/index.md。

| 评审方与 UTC | R2/HOST08-D2 内路径及 SHA-256 | 限定设计结论与关键判断 |
| --- | --- | --- |
| A，/root/design_a7，13:51:25–13:52:02 | `design-a.md`，`1b58436a689071bee67a367fdd7f3d4f67e5f3483f428415e625c5bb4867e4dc` | 未通过。认可写入与验收分开。A1 句柄变化被查名错误掩盖，A2 脚本阴性断言不能拦住错误成功提示。显示截断后复读补齐 |
| B，/root/design_b7，13:51:22–13:52:11 | `design-b.md`，`9d53516aadddb6b0913bbe29f1849e1802bc4de1feaa481135c7a6f8f1dcc6b2` | 未通过。B1、B2 同上。保留精确编辑原请求、旧对象敏感日志与顺序观察风险 |
| DeepSeek，13:48:08–13:49:44 | `mcp/request-01-deepseek.md`，`c3f5a925130a94395728c4c74352bbea03b9d0b95ac5a518360d81cc87dfc7c0` | 限定通过。建议说明内部缺行、拒绝特殊权限位、验证目录搬迁、元数据失败与持久来源，复验 W-01、W-02 |
| Kimi，13:48:08–13:51:54 | `mcp/request-01-kimi.md`，`f0a7b7215d26c709d973314dfca2e4f88dcf5a7c228460dd1ded01703a2c0016` | 限定通过。指出历史函数片段缺末括号、相关测试不足、移出文件缺实值和锁断言、旧类型调试信息暴露 |

D2 作者及两份外部意见认为分类已足够。A1、B1 的反例表明先拿到的观察仍可被稍后的错误丢弃。错误虽不会发出有效预期，却直接违反 WP4。采纳为阻断。A2、B2 是检测盲区，实际 D2 示例输出正确，仍须修正。原版不追认通过。

## HOST08-D3 · 独立设计未通过

2026-12-26 UTC 14:20:10。R2/HOST08-D3，North523 至 Mint384，186655 字节，4415 行。Rust `bcc1d8dd2c34d791ec96bc22e080bc647205da69` 的 Hosting、Coding 源与最初基准一致，lane/gui 同版。仅在隔离原型及独立消费工程修订。

- W8-6（A1、B1，WP3、WP4）。在 D2 副本的 B19 末尾追加本版 B38，以 B39 给原 B18 加两处一次性测试注入，旧检查看 B43。运行 `cargo test --frozen --lib combined_`，B40 退出 101。已见长度变更却报 Unavailable(Denied)，有效同长正文已不符却报 Unavailable(Io)。D3 B18 L76–179 先验结构，再保留正文、末次句柄、原名三项结果，已见冲突优先。缺证依次选末次句柄、查名、正文。B19 L325–477 分别验证查名权限与 I/O、仅查名失败、已见长度或正文改变、句柄失败但查明原名已失。D3 初步三例通过见 extra 的 evidence/initial.log，扩充后见 B25。
- W8-7（A2、B2 及 Kimi，WP5）。B41 抽取 B44 的原 missing 分支，插入冲突的成功提示，B42 仍退出 0。D3 B31 显式检查命中与 grep 异常，B26–B27 复用同一注入退出 1 并命中指定原因。B23、B32 实跑核对移出内容、原名缺失、两把锁和临时目录释放。示例及下游两配置退出 0，现场丢失退出 1 并保留已写提示。B33–B34 只因误引 production 返回 101。
- W8-8（DeepSeek、Kimi、B 的安全与运行建议，WP1–WP4）。B38–B40 同时复现旧版允许为权限 01700 的目标制订计划。复制普通位会丢失特殊位。B17 L334–383 将元数据并入同次输入采集，制订替换计划前检查 07000 掩码，B20 的编辑走同一入口，缺内部行的保守错误见 B18。B16、B22 L285–327 脱敏旧 Operation、Effect 的调试显示，验证回执后移走项目再原地重建同文副本时旧实例报冲突，重开指纹也不同。未宣称祖先迁移与提交原子互斥。特殊位拒绝对旧使用者的实际影响须在 Hosting 正式准入合并前复核，不能在此更改已交付授权范围。
- W8-9（Kimi，WP3–WP5）。B35 补全 D1 L59–100。复构旧失败可在 HOST08-D1/prototype 的副本以 HOST08-D2/evidence/initial.rs 替换 proof.rs，差异只有末尾追加 structural.rs 两测试，再用 B36。B37 和 B10–B12 沿用旧条件记录。D3 运行 `bash run.sh`、`bash client.sh`、`bash import.sh`、`bash negative.sh`，定向格式和 Clippy、17 内部与 9 公开契约通过。第一版负例只松动句柄链接检查，新增目录项检查仍能阻止误签，脚本未达预期，见 extra 的 evidence/guard.log。B26–B27 同时松动两处，连同后读污染、漏改税率和矛盾提示均检出。按必要范围补齐直接关系，未复跑无关历史测试、整包、全仓或质量工具组。
- W8-10（前置与真实链路，WP1、WP5）。继续 W8-5。上层另存原请求、审批代次及写入意图。W-01、W-02 后复跑准入与锁竞争，C-04、H-07 在持久化、真实命令和恢复时验证实际来源。当前只核文字反馈，无产品 UI 验收。

B02 L47–51 的 WP1 对应 B09、B16–B22，WP2 对应 B16–B23，WP3、WP4 对应 B09–B12、B17–B27、B35–B40、B43，WP5 对应 B01–B16、B22–B34、B41–B42、B44。B29 映射 consumer/src/main.rs L1–135 同 B23，consumer/Cargo.lock L1–489 依次同 B14 L1–243、B30 L1–9、B14 L244–480。两件全本摘要在 B29 与 extra.sha256 一致。mapping.txt 列出 D2–D3 对应摘要、完整行区间及变化，未沿用旧结论。

作者 /root/write_proof 的 self.md 覆盖下方所有块、映射和跨块关系，按五视角同意限定设计。独立评审结论见下。当前未通过，禁止据此启动正式实现。

```text
20fe7212a179cdd180f7f0b460ce30e8103e28c601ebdcff03a2482895dc2bc2  HOST08-D3/request.txt
ef52bdcedd2dda411855ffed2318e58940371525a68976cd69d4063b3ed9d415  HOST08-D3/files.sha256
469d09f0d83f05391407e32963f11cb72c2f535124286e315f967ea66dabfaa9  HOST08-D3/ranges.txt
ab03aafd834fa28be69f4483bba5d408461a8b27b327517070ca08b3a097a87f  HOST08-D3/mapping.txt
e86c217c52a7dbf0105171cfab16b732408ad696465d23baf8b8569fc75d2903  HOST08-D3/extra.sha256
dd76a0057d755bd86aa35610fa918f39943e8b4bf859a8fb5d474ccbff65e1ef  HOST08-D3/self.md
```

已逐项比对归档的 `HOST08-D3/ranges.txt` 与 `HOST08-D3/files.sha256`。B01–B44 的路径、全部行区间与原件摘要按相同编号对应。

### D3 评审汇合

2026-12-26 UTC。两名评审均声明隔离新建，未参与候选研发、测试或修订，未见他人意见。各自静态审阅 D3 B01–B44 的全区间、B29 两份映射、WP1–WP5、跨片关系和五视角，未运行卷中程序。两份外部 MCP 请求均未发起，不计入覆盖。

| 评审方与 UTC | R2/HOST08-D3 位置与 SHA-256 | 结论 |
| --- | --- | --- |
| A，/root/design_a10，14:23:07–14:24:12 | `design-a.md`，`1166123c1c78ef2ebb5ca614eac87340c0c7e89edd4ab91e53d899e9c2e0d1f1` | 未通过。WP1、WP2 和限定 WP5 成立。A1 发布后第一次句柄查询看到多链接，后续查询失败却仅报缺证 |
| B，/root/design_b10，14:23:08–14:24:13 | `design-b.md`，`ad80c95c10c8e55913161458de0b9e49c38ce761e89ee279657bfd64312818c1` | 未通过。认可 WP1、WP2 和限定 WP5。B-1 指出额外链接在两次读取间被移除还可能产生可比预期 |

作者初评以 D3 B18 的三项独立核查为边界，遗漏 D3 B17 L579–595 先调用 B21 L15–30 的真实观察。两项反例均在副本复现，前者违反 WP4，后者会错误延续 WP3 归因。均按阻断处理。仅传递有无 Git 见证仍会混淆冲突与查询失败。

## HOST08-D4 · 独立设计未通过

2026-12-26 UTC 14:27:57，R2/HOST08-D4，Pond832 至 Reed365，223962 字节、5274 行。Rust `014ab9d2b224a074312b91bc7dc1ae6445b531ca` 的 Hosting、Coding 源与原基准一致，lane/gui 同版。旧卷保留，正式实现未改。

- W8-11（A1、B-1，WP3、WP4）。D3 副本追加本版 B47 至 read_faults.rs，在建立 Git 见证和生成证明之间加入测试检查点。旧顺序、句柄检查和 Git 见证见 B48、B49、B21。同步后加链接，在检查点分别安排后续元数据出错和移除额外链接。运行 `cargo test --frozen --lib shared_first_`，B50 两项失败退出 101，观察到 Unavailable(Io) 和 Projected。B51 修正后初验两项通过。
- W8-12（WP2–WP4）。B17 L579–591 提交者持有 B18 L69–201 的首次结果，B45 L98–121 只从中构造目标见证，不再自行读取句柄。初查冲突停止读正文，初查 I/O 也不补读。后续专属条件仍由回执核对。B19 L479–673 扩充真实 GitSnapshot 采集和 compare，验证首次冲突、单独缺证、正常投影、旧入口与取消、双锁释放。临时目录内生成合成对象与空 v2 索引，未运行 Git 命令。缺证时目标可相符，非目标后写时也可相符，两种都不补签。范围依据为 B46，旧逻辑仅作 B21 基准。
- W8-13（WP5）。定向 `bash run.sh` 通过格式、Clippy、22 项内部和 9 项公开契约。B26–B27 的 `bash negative.sh` 重新插入第二次初查，命中错误 Projected 并退出 101。另四项干预均被识别。B31–B34 的 `bash client.sh` 和 `bash import.sh` 复验新提交路径，示例和下游两种配置退出 0，缺失现场退出 1，误引仅 E0432。W8-10 的正式边界继续有效。未复跑整包、全仓、专项质量工具或产品 UI。

B02 L59–63 的 WP1 对应 B09、B16–B22，WP2 对应 B16–B23、B45–B46，WP3、WP4 对应 B09–B12、B17–B27、B35–B40、B43、B45–B51，WP5 对应 B01–B16、B22–B34、B41–B42、B44、B46。B29 映射 consumer/src/main.rs L1–135 同 B23，consumer/Cargo.lock L1–489 依次同 B14 L1–243、B30 L1–9、B14 L244–480。两份全本摘要见 extra.sha256。mapping.txt 给出 D3 至 D4 区间、摘要及变化，未沿用旧版结论。

作者 /root/write_proof 已在 self.md 复核所有块、完整映射、跨块关系及五视角，限定设计自评通过。封卷时尚缺独立 A、B 和两份外部结论，后续回执见下。

```text
1208a2df80efcbbf932ec35fba3363bdfb0d4c32dee3fd4d2329842f3797c2a6  HOST08-D4/request.txt
eefeb2398739806b8a97c13c4da95c96f3226ecf26838d5f83efab42c37a9bc4  HOST08-D4/files.sha256
8f6e8aea53cce38ce03d985ba5ec86452eeac21f460ad53ebfca960e3cd033ba  HOST08-D4/ranges.txt
d2d7a12d18632959f699701e69c5987b7bb644fc9a7436169e59726f2a5cc072  HOST08-D4/mapping.txt
336353de300c0d771e39358664900ee3a99cc9808c5c98dc5d678e46b45a4f37  HOST08-D4/extra.sha256
305fe537611a5ce7c573bacf42f79633a2bf33f0d8e88b552a4fc50ffff63da4  HOST08-D4/self.md
```

已逐项比对归档的 `HOST08-D4/ranges.txt` 与 `HOST08-D4/files.sha256`。B01–B51 的路径、全部行区间与原件摘要按相同编号对应。

### D4 独立意见及判定

两位独立评审均声明未继承上下文、未参与开发、未见他人意见。均核对上述 D4 原卷 B01–B51、WP1–WP5、两份下游映射与跨块关系，静态复核卷内材料，未执行命令或实操 UI。两人均因首次已知长度冲突丢失而**未通过**。外部送审受阻，DeepSeek、Kimi 均无本版回执，不能沿用旧版结论。

| 原件及 UTC 时间（2026-12-26） | 结论和后续处置 | SHA-256 |
| --- | --- | --- |
| /root/design_a13 · HOST08-D4/design-a.md L1–32 · 14:36:04–14:37:37 | A1 阻断，见 W8-14。A2 误参数，见 W8-16 | `10a69e3cacf088540614928f392a20cea333c9b0af6bf9c16a7fea78c477ce99` |
| /root/design_b13 · HOST08-D4/design-b.md L1–26 · 14:36:12–14:37:36 | B-01 阻断，见 W8-14、W8-15。B-02 测试命名、B-03 副本保留，见 W8-17 | `5580882889eceb7a1a51bd633a83402c29f22dde1c779a2a4341be3110841ec7` |

## HOST08-D5 · 已准入单文件的设计通过

2026-12-26 14:41:51 UTC，R2/HOST08-D5，Maple513 至 Fern928，254203 字节、5815 行。Rust 基准和 lane/gui 资料与 D4 同版。在独立目录复制前核验 D4 的 51 项与补充 50 项文件摘要，只复制原件和日志，不纳入控制副本或构建目录。未改正式源码，未访问 Python 测试或示例。

- W8-14（A1、B-01，WP3、WP4）。采纳。D4 B18 只将首次长度用于后续元数据核对，D5 B52–B53 留存旧代码。在 D4 仅加 B19 L675–755 的回归，B54 显示 3 败 1 过，退出 101。3 字节改为 6 字节叠加读错得到 Unavailable(Io)，清空后查名拒绝得到 Unavailable(Denied)。B18 L143–149 先对比批准字节长度，确认不符后不再查名和读取。B19 用一次性故障点核对未调用，等字节数“价”仍分别保留 Io、Denied。确认原写入摘要、后读、双锁释放和 Git Superseded，均不改原回执。
- W8-15（B-01 及扩展复现，WP3、WP4）。首次长度相符，取样时改为单字节无效文本，末次句柄和查名均失败也会退化为 Unavailable(Io)。B17 L297–326 分开限量读取与解码，B18 L125–172 对成功的受限样本先判长度。B18 L356–380、B19 L728–755 核对异长无效 UTF-8、NUL、超限均 Stale，等长非法文本且无其他冲突仍为 Unavailable(Denied)。普通读稳定超限仍为 Limit。权限用例改成等长非法文本，以免长度冲突遮蔽权限判断。B55 的五项回归均通过，B26–27 分别移除两处长度判断后触发预期的缺证误判。
- W8-16（A2，WP5）。采纳。D4 输入拼错仍完成演示并退出 0，非 UTF-8 参数 panic 退出 101，见 B56–58。B23 L48–56 使用 args_os，B31–32 复验未知、非 UTF-8、空、多余参数，均只显示用法并退出 1。无参示例、独立下游 base 和 extra 退出 0，missing 保留写入且退出 1，误引上层仅 E0432。无产品 UI 或正式审批。
- W8-17（B-02、B-03，WP5）。采纳。B19 L542 将 lookup_failure 更名为 handle_metadata_failure，匹配 POST_STAT。历史 B47、B50–51 保留旧名称。B26、B33 在退出时仅回收各自创建的副本，实测根目录不再留 control、import 或测试临时目录。用 `cargo clean --frozen` 分别清理本版原型和下游构建（360.0、245.3 MiB），D4 原件未改。
- W8-18（验证及交接）。B59 记录命令与边界。B55 先跑五项，B24–25 用 `bash run.sh after-length-tests` 排除已测五项，再通过 22 项内部和 9 项公开契约，合计 36 项。格式和指定目标严格 Clippy 通过。B26–27 七项干预均被识别。B31–34 核对真实退出值和业务结果。历史反例与未改旧依赖按摘要沿用，不计为新运行。当前 PATH 无 Dryer、Crapper、Mutator，未测 CRAP、覆盖率或全仓，不将手工干预等同专项检查。W-01、W-02、W-04、W-05、C-04、H-07 和真实集成依旧开放。

### 材料与同版结论

B02 L70–74 的 WP1 关联 B09、B16–22，WP2 关联 B16–23、B45–46，WP3、WP4 关联 B01–12、B17–27、B35–40、B43、B45–55，WP5 关联 B01–16、B22–34、B41–42、B44、B46、B56–61。B29 逐行对应 consumer/src/main.rs L1–139 与 B23，consumer/Cargo.lock L1–489 与 B14 L1–243、B30 L1–9、B14 L244–480。mapping.txt 对应 D4 至 D5 每份文件的范围、摘要和变化，B60 补录未改支撑材料与回归片段的映射。核对 61 块封卷、50 项补充摘要和下游两份映射均相符。

作者 /root/proof_fix 在 14:42:10 UTC 对本版清单完整区间、两份下游全本和 WP1–WP5 逐项自评，限定设计通过。以下按实际时间分别记录封卷后的独立复核。

```text
80145b2704d34213655350f40db51244aa0f0d863f48817ddcd18a60e49d1ca9  HOST08-D5/request.txt
60eb956a1ae3ab922ff478a8f67a6fc480e2c4dcb89fbf737f9ff7010123beae  HOST08-D5/files.sha256
3eeaa10bbeff63126912fd4efec37a9b1c4822212c7ce122c80aae12503c193f  HOST08-D5/ranges.txt
2b4c073f52021b19fb2fe9448b13ed9d225a807f9fbd451e43a9607a54255f6e  HOST08-D5/mapping.txt
59bf9097aaaa15b515b857ebd41cb3fe8b527c63dc92af1244d48434382acc8d  HOST08-D5/extra.sha256
dea9ac32775c0aeb6aa8f9995c03bea860c6c2267be0a7da384251be4a9c87f8  HOST08-D5/header.txt
0d43d5dff3b5ea6349693939d103b8c3c168afdc326f848541eca06f18e3fc38  HOST08-D5/self.md
```

已逐项比对归档的 `HOST08-D5/ranges.txt` 与 `HOST08-D5/files.sha256`。B01–B61 的路径、全部行区间与原件摘要按相同编号对应。

### D5 的复核与边界

两名独立 Codex 评审员对 B01–61 及独立下游重组都限定通过。仅受信单文件场景。接受 A08-1、A08-2、B-L1、B-L2。写者交接、私有状态与目录迁移、额外授权范围、最后观察后的编辑器变更、特殊权限、日志脱敏与证据保留仍须实际汇合。旧调用处若丢弃加强的证明，后续履约就不得声称已经确认产物。两份外评与最终结论见下。

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
2391454435d14d5e3a177f15ed2ebfefcddb0177cfe74681a1cb128b1fedbc47  HOST08-D5/design-a.md
8e6e9264c418d0d43b95b7475b29419cf47064913927890826bdb1bfa7a2898e  HOST08-D5/design-b.md
```

### D5 五份结论汇合

2026-12-27 01:06:08 UTC 经各自 MCP 并发送审。DeepSeek 于 01:07:12、Kimi 于 01:08:44 返回，分别明确通过 B01–61 的 WP1–5，核对两处锁及下游入口的映射。均为静态复核。结合作者和两名独立评审，**本次设计通过**。适用于 Linux 本机、受控临时目录、已准入的一个既有文件，已知冲突优先于随后读取失败。未取得主程序实现与四端验收结论。

- W8-17。采纳两方对实际保存安全的限制。B17–19 和 B45 同一发布句柄的首次观察可证明如何构造预期，不能防止外部任意写入。Hosting 在正式汇合前完成 W-01 与 W-02 的根隔离、撤权、目录变化和多进程混合竞争验证。保留非协作写者最后一次检查后的风险。
- W8-18。采纳两方对消费与恢复的限制。B09 写后读取仍允许误签。Coding 与 Harness 在 C-04、H-07 使用同一批准、持久意图、真实命令和原始回执，结果不明时禁止自动重试。用 F08 的三组现场变化、正反对照、断电与回执丢失复验。不得以此轮放行签收。
- W8-19。采纳 Kimi 对未改支撑材料的意见。B60 只证明摘要映射。Hosting 正式轮须补审核对 Git 读取、运行时及旧依赖的实际交付树、资源上限、敏感字段和全部受影响测试。未审旧依赖未纳入本次设计变更。

以下为 R2 归档路径。送审时间和返回时间以 UTC 登记，完整问题按前缀及正文顺序拼接，SHA-256 为 `f34af34a822011b4fbaefed9efc8132d144eaddd0f64629035f4fa756480d79c`。

```text
9d1408b8ee773c22e5251f08e17c95b41aea9ac14be82946282261d2101039d0  HOST08-D5/mcp/full-01-deepseek.md
4f4ac2e3ba1e9c4e3487a2ff5569bbf9da641e9bad9233ddfdcaabbb7f5c48c3  HOST08-D5/mcp/full-01-kimi.md
05d9e195333fb3fa88238120bec52c94ef73d45401977cf5d7b19d500b831bc5  HOST08-D5/mcp/full-01.prefix
8cd6bee3e1b95fbb276815e4a595b543b5cdc0f17e5a5dfa4033dae9dabcd573  HOST08-D5/mcp/full-01.start
```

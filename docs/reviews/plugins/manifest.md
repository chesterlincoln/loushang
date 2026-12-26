# PL01-R2a · 本地声明的发现、检查和预检

[现状与缺口](../../baseline/plugins/manifest.md) · [黑盒契约](../../proposals/plugin-manifest.md) · [逐包台账](../README.md)

## PL01-D1 · 黑盒设计通过

责任包为 Harness 插件模块。P04.1、S06/S20、J13/J25，触及任务 B/C 准备阶段。核对 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，Rust `e66eb056b1f4155f7c5d26539c64698b116ba088`，具体依据见基线。未改动工作区实现。归档目录为 `/home/chester/.codex/visualizations/2026/12/25/01a2ada0-e19f-78f1-9225-093efc874989/R2/PL01-D1/`。独立原型复制同版 src/foundation 和 src/harness/plugins.rs，后者仅新增 manifest 模块导出。

| 归档 | SHA-256 |
| --- | --- |
| request.txt，18 块完整正文与五视角问题 | `7ca2fe8cae3a632a0a486846d45aa70ffde1110cf5ec3c041c7235779d6471cd` |
| files.sha256，逐文件清单 | `a8b25b64cb62b8ae91686a1027442a19f0728896fcac7905f4d406e1641d870b` |
| results.txt，独立运行及退出结果 | `635059aacdb52d831f627bd9ec7b0d1f5b926df5b8a522ccfd0b5fc82e9a13c9` |
| self.md，Codex 自评 | `27fbb115e9e3faa41d248ae6d286b7a05cf039cf9e54c74e179bcd22f1cf8e69` |

2026-12-26 04:59 UTC 在独立工程 prototype 运行 fmt、全目标 check 与 Clippy、测试、plugin_discovery、plugin_conflict 及 legacy_probe。全部退出 0。8 个公开契约测试与 2 个 Foundation 内部测试通过。实测先列名、再读取、按依赖排序，活动工具数保持 0。重名提示双方，重选后仍未授权。旧入口接受位置数组，新入口拒绝。准备中曾遇测试格式宽度超限、Clippy 冗余单元值和独立 rustc 链接失败，分别改用精确字节填充、空分支和 Cargo 独立探针后完整复验。送审材料按 files.sha256 校验通过。

2026-12-26 05:00 UTC，Codex `/root/plugin_author` 五视角自评覆盖完整材料，设计自评通过。确认所选快照与会话活动状态分离，预检冲突、实环和失败保旧有证据。正式实现须补读中变化与枚举错误、图和字段边界、旧插件回归及分层构建。后续 PL01-R2b/c 仍须验证统一准入、事务发布、授权和代次、完整贡献、真实产品和客户端。按临时指令暂停外部 MCP。

同版材料共 2,225 行、94,524 字节。A 与 B 分别复算全部 18 块和请求摘要，均确认首尾词 PL01-D1-霜叶-37 与 PL01-D1-林泉-69，覆盖五视角及汇合义务，无中断或阻断。两方只审材料内的运行证据。以下记录均为 2026-12-26 UTC。

| 时间、身份、结论 | 归档和 SHA-256 |
| --- | --- |
| 05:01:19–05:02:18，Codex 新 agent A `/root/pl01_d_a` 明确通过 | agent-a.md `0b37846ae841598c292ea0582f02975cd1f2984c3876bc3d7cfa858cf1560483` |
| 05:02:35–05:03:17，Codex 新 agent B `/root/pl_h_b` 明确通过 | agent-b.md `9d6dde6d065753a06d336b53b3ed3017717bd69df6455a48ea346d1f0bbc5e75` |
| Codex 集成复核通过，确认旧路径与跨层义务 | integration-review.md `ca71ad9655ed28665ff80ae53657bdbbc7528a130837a2e8855605f6eb7866c6` |

三方同版设计通过，进入正式实现。采纳 A/B 的全部非阻断建议。目录按原始字节核查全部非点项重复，避免异常枚举留下不完整结果。合并 v1 字段验证以消除规则漂移。公开文档详列错误定位、目录标识映射和补齐缺项的方法。补验枚举及读取失败、系统能力缺失、跨挂载、字段与图边界、同源不同修订和旧插件回归。受控目录映射的实际展示、封闭旧安装路径和发布代次由 PL01-R2b/c 承接，仍属必交。

## PL01-I1 · 正式实现待独立评审

[正式设计与使用](../../design/harness/04-plugins.md) · [源码](../../../src/harness/plugins/manifest/mod.rs) · [D1 契约](../../../tests/plugin_manifest.rs) · [边界及图验证](../../../tests/plugin_manifest_edges.rs)

Rust `224662b23be6eff1246ea3eec20222ab2a9b4870` 加清单所列本次改动。归档与 D1 同级，目录为 `PL01-I1/`。请求含 28 块、3,041 行、134,737 字节。独立工程 isolated 下的正式源码、测试、三个示例和样本与主工程逐字节相同。D1 契约测试和两个公开示例沿用原件。主工程无新增依赖。

| 归档 | SHA-256 |
| --- | --- |
| request.txt，完整正文与问题 | `e17083f1928f82d1e1f97ef01121fe64a6e84a673f49dc6ade5775bed5fb8614` |
| files.sha256，逐文件清单 | `6180d7d4f0dd151e4d911afb92c8b49e3ad8b42a11a4588d46a92d243b68c71c` |
| results.txt，隔离工程及故障验证 | `67f2cff246b00dd1de8cb534bd3abbe314cc540bdba12eb533e6d6c9e481ccb6` |
| workspace.txt，主工程模块回归 | `265b8679625248573adc27439955301a3a3707e45931027ef1f82be216505642` |
| self.md，Codex 实现自评 | `7360781dc80a408c69610fe7a60bf22f4dbf5d6503825ca342734b5cf5057549` |

2026-12-26 05:07–05:08 UTC，在主工程复验 3 项内部测试、8 项 D1 契约、4 项补充测试和 6 项旧插件回归，三个示例成功。脚本语法和改动空白检查通过。隔离工程通过 fmt、全目标 check、Clippy、测试（另含 2 项 Foundation 测试）、Rustdoc 严格检查、三个示例和位置数组差异探针。

- D1 所提去重和错误定位已落实。核查目录全部原始名字，重复非候选或中途错误均无局部结果。固定描述符后变更长度被拒绝。使用根目录到 proc 的真实挂载边界验证禁止跨挂载。四次 strace 注入分别使打开根目录和子项返回 Unsupported、重开 procfs 文件返回 NotFound、枚举中途返回 InputOutputError。每次示例均按预期退出 1，枚举失败无候选输出。
- D1 所提兼容和边界验证已落实。共享 v1 字段和摘要计算，旧入口位置数组探针核对 ID 和摘要，新入口精确返回 Schema。新增同源多修订、文件名 64/65、说明原文 512/513 字节、非零下标断言。四包 4,096 种图逐个与全排列判据比较，环核对逐边关系及首尾。
- 目录标识与宿主路径映射、如何补齐 Missing 和重选由正式文档说明。实际授权、旧入口统一准入、PL01-R2b/c 和 S20 实例图仍待联调。已给四个依赖 Harness 的分层装配增加 Foundation。并行 H01 改动未纳入本模块送审。完整工作区回归与七组分层实测由汇合阶段执行。

2026-12-26 05:09 UTC，Codex `/root/plugin_author` 完成全部五视角和材料自评，PL01-I1 自评通过，无已知节点阻断。两名独立新 agent 尚待同版确认，实现评审未闭合。

```text
Codex 新 agent `/root/pl_i_a`，UTC 2026-12-26 05:10:08 至 2026-12-26 05:11:09。仅读指定的 request.txt。首词 `PL01-I1-青石-45`，尾词 `PL01-I1-云汀-72`。全件实算 SHA-256 `e17083f1928f82d1e1f97ef01121fe64a6e84a673f49dc6ade5775bed5fb8614`。分段通读 1–3041 行、134737 字节，保留原换行、去除标题和分隔空行后独立重算，28/28 块与清单逐一一致。无遗漏、无中断。以下行号均指 request.txt。只复核所附结果，未另行运行工程或核验外部工作树。
评审者 Codex 独立 agent `/root/pl_guard_i_b`。开始 2026-12-26 05:11:47 UTC。首词 PL01-I1-青石-45，尾词 PL01-I1-云汀-72。实算 request.txt SHA-256 为 `e17083f1928f82d1e1f97ef01121fe64a6e84a673f49dc6ade5775bed5fb8614`，134737 字节，3041 行。已分段读完，逐块实算 28/28 摘要与卷首一致，无中断或卷内遗漏。仅核阅所附实测记录，未另跑工程，未跨卷取证。
结束 2026-12-26 05:12:33 UTC。
e17083f1928f82d1e1f97ef01121fe64a6e84a673f49dc6ade5775bed5fb8614  request.txt
569dc047dba6c64cf7267eca86fce424b70125cc6bb76ba989887d20f2666f8e  agent-a.md
6bd39c95c9634907b46d7e6f4d819e305074a8c4f447f5fb51cebe2d238fbbbc  agent-b.md
7360781dc80a408c69610fe7a60bf22f4dbf5d6503825ca342734b5cf5057549  self.md
796184db3731c550466a97b24cf3b4c7763c6a4d7c6be9c22981792f62b044ce  integration-review.md
3f87be5042e53b8c7b5ba510b3e45b3677f249e3f09e9d9548b664305d2607a1  verify.sh
7d31389702ae8b5828d14b4e78b897a5375b57b7c3e230a39bc0b38cff6384e4  more.rs
647b0b570e2d771084cfe465a55c6ee1cc2b75ac678efb938ba2543c51eb2a39  extra-check.log
```

PL01-I1 通过。整合自评和两名独立评审分别核实同一版文件，A、B 各自核验 28 项和五视角，均确认本节点通过。采纳同长度写入测试，固定原修改时间再以相同字节数改写，实际返回 Changed。采纳 A 关于验证脚本取反条件的提醒。将故障输出检查换成显式退出，四种注入重跑通过，再故意把“预检结束”混入失败输出，脚本正确拒绝。额外脚本及测试只用于复验。

合入 Foundation 后在独立目录实际执行 sh scripts/check-layers.sh，七组编译与示例、错误输出和反向依赖负例均符合脚本判据。固定 81 份文件，返回后逐一对照工作区。此批含尚未完成审查的 H02-R2 写者，后者变更时须复核。全工作区回归另记。采纳来源展示与实际组合建议，统一准入、撤权、重载与发布在 PL01-R2b/c 和客户端另验。分层证据在 BATCH-sessions。

```text
85e9ff9977c6588cf6664b5755c605381b67c4376e8642c9d09d0030a0c0b3c2  layers.sha256
65a150030a49dee66da4981915cf2115f3de3bcc73e76f8df06ab560ac26fea0  layers.log
```

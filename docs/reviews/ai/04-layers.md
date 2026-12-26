# AI 04 · 多来源模型目录

## 设计自评

参考 lane/gui 0ab5bc1c26d9 的 Model 和 ModelSelection。Codex 先核对冲突与替换场景。独立调用者应能通过同一完整 ID 看到胜出的整项配置、来源和回退，移除配置后无调用副作用。用户与项目分组用具名字段，避免参数颠倒。原型以已有严格追加入口分组，在内存表按 ID 线性替换。四项测试与离线示例通过。不能把原型用于生产，它尚未处理已分层目录再追加、跨来源适配器复用，也不处理文件信任和历史权限。正式版增加相应负例并控制合并复杂度。不可把入选视作授权。

送审的补丁相对 2bb906bb1。完整测试与示例另列。临时日志去除编译路径。原型以代码和材料摘要定位。

## AI04-D 送审清单（SHA-256）

```text
3f0edaff17be904533ea2743c9d6a96a8802e59550d1fab8d6ef81fec9a9b777  docs/proposals/ai-layers.md
0ab9082b3e7129a46dad1e5e5e1afc48a1ed3d32f6d2ac21d101b09902819500  src/ai/catalog/layers.rs
c0664197280fd8a32b057ef2d7f2931cbe05ab65a26748271bb04c475203abc3  /tmp/ls-a04-d.patch
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
eb405135862697eb7e87754da0dfe6213a5eb3563131f0b74f0322cb9b05d3d1  tests/model_layers.rs
d0d3ed36ed3aa27493c8364f9e59cb5aa0a40e63e39214155daa249d353d7872  examples/model_layers.rs
f5871ba42eb7930bb2dbfa8ab8fbf8264edfcbdb86bcc3ec39be8e24a2dfe9c4  /tmp/ls-a04-d.log
```

## R2 · AI04-D1 自评

2026-12-26，从 78cf31b6a 恢复。上列旧清单 7 项摘要相符，原型 4 项及目录 11 项测试、离线示例重跑通过。历史材料不算 R2 通过。新增反例复现两个问题。合法覆盖后追加无关端点误报 EndpointConflict，凭证绑定的同名模型从用户变为项目时 prepare 仍返回请求体。修订内存原型后 7+11 项与示例通过。

Codex 设计结论为本节点可以进入评审。产品上能解释来源、撤销覆盖，失败不污染已有快照。SDK 与宿主分工清楚，严格追加独立保留。工程上复用已有校验，线性原型仅验证语义，正式实现需要避免嵌套扫描。测试对照旧行为出现预期失败，未发真实请求。外部示例可直接从完整 ID 恢复，仍应示范刷新错误处理。P01.3、P03.2、P07.1、P08 另验跨会话隐私和授权。没有依据认定产品已能安全切换。

### AI04-D1 结论

三方明确通过离线分层 SDK 设计。两方均覆盖相同材料，回复末标记一致。Codex 核查后确认可进入白盒，不代表真实请求或产品接管验收。

| MCP | UTC 2026-12-26 | 结论与处理 |
| --- | --- | --- |
| DeepSeek | 00:51:20–00:52:33 | 通过。正式实现替换全扫描，补同端点合法追加、错误优先级和先失败记录 |
| Kimi | 00:51:20–00:55:22 | 通过。补协议、显示名、价格、认证和传输提示变化、文件错误顺序及 Clippy。完整回归按 R2 在收尾进行 |

原始材料与回执按本地归档 R2/AI04-D1 的 SHA-256 核对。首次复建旧版本误复用另一实验的构建目录，得出相反结果，丢弃该次结论。独立空目录从 78cf31b6a 加原 AI04-D 补丁与 layers.rs，运行相同的 7 个测试，稳定复现两项失败。

```text
7ae9b9f3bd9b541fdecd18476189d6f7b2ac2d82e039fa2885713a02795a5b2d  request.txt
5e5dfffb172e2e046220dddea283e0e68eaa4b3cbe6301ef4f6d377e6214107c  patch.diff
1ac45de929fd52d08caf776931d3cc590d90f9aeb9633adc6e8a8fec80dbf4e1  results.txt
cc93d0fbd48b305a83f027f923ed1e18739bd40dc62e674886af839b0bb47b9b  before.log
9f3e5b110c0882579e3a2437440adec41195e24dc24ad14c5c86aa1515d6d26d  deepseek.md
05bb1a60b2d4a1f4d0d6848188c9d8fc76ff9a8e16b005c6fd40f387573b9910  kimi.md
e60ef54286bbb231db737a7d7d20a729747d567349f1267b986bf3ebf05c3580  docs/proposals/ai-layers.md
0ab9082b3e7129a46dad1e5e5e1afc48a1ed3d32f6d2ac21d101b09902819500  src/ai/catalog/layers.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
0e93df5a5b1c469696687bb8b67fc58842d4249bb91c9b44288514c8227ef5c7  tests/model_layers.rs
d0d3ed36ed3aa27493c8364f9e59cb5aa0a40e63e39214155daa249d353d7872  examples/model_layers.rs
dfd3fe0680d24a360aa1630cfc7acda6c5dcba91f7ecbd6eea2d05afbe1c5c9c  docs/baseline/ai/README.md
0a1caf23e32181f2667ff9c57ebd76cc9735c3b4c5eec613c8e3b6528afc4a0a  src/ai/catalog.rs
7bd3db055488e672d73a653989c6828b68685f98d6fc2b92734ceeb935f3f6c1  src/ai/catalog/load.rs
4300921adec540f641964046bb59603da21d2a698bff0834734fc136958509d6  src/ai/http.rs
77c3d4da231cb4cf155405ee955914bd2121f0c17024880b306e3d34cf52b0ce  src/ai/mod.rs
```

## AI04-I1 实现自评

Codex 对照 D1 的四项契约核查实现。每层独立端点索引，完整 ID 的有序表只保留获胜配置。追加只检查新项和旧目录中对应端点，保留旧快照。分层构造不产生 Explicit 路由，唯一追加入口禁止与非 Explicit 共享端点，故首个兄弟检查充分。Model 全量相等覆盖认证、来源、传输和默认设置。目录无法证明同内容同来源的两个项目具有相同授权，宿主仍需隔离。

重复运行 Example 验证配置损坏与主动撤除是两种结果。追加多文件优先级、同端点合法兄弟、协议、显示名、价格、认证及头部变化测试。工作区格式、相关 Clippy、目录内部 3 项、目录外部 11 项、身份 2 项、调用 21 项、分层 9 项及三个离线示例通过。自评通过范围限 SDK 本次增量。真实请求和会话隔离留给后续节点。

### AI04-I1 结论

三方明确通过显式分层目录的正式实现。2026-12-26 UTC，DeepSeek 00:57:41–00:58:17、Kimi 00:57:41–01:00:29 均返回末标记并确认无阻断。两方都核查了首个兄弟判定前提和适配器凭证边界。按建议增加所有三项来源组合和三端点简写的外部回归，另列运行证据。规模基准在 AI 集成时核查，CI 与全面回归留给项目交付阶段。没有将 SDK 通过计入四端或产品模型验收。

归档 R2/AI04-I1 的输入、结果及回执 SHA-256 如下。patch.diff 相对 78cf31b6a，未跟踪的 layers.rs、测试和示例另列全文。

```text
da61ab48e58518c1cabd8afe37390d2de0e694cd66cd854edbafae6313be8648  docs/design/ai/04-layers.md
c03ff164db49c7ac1950bf36c7844788aa16872f530156be5256a9c14903a71c  src/ai/catalog/layers.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
6d4401bb2ede08e0b8ffb170044c2d1310041a862a32dfaf7d39d7dca2c154af  tests/model_layers.rs
abc493245d0590a6f500e9614f31cf94349761455ad6e1240505ec700868a282  examples/model_layers.rs
9e96f0362ee8947bf525210f9542f18617e80988e5e77a7ea1d9f0a04988847a  src/ai/catalog.rs
7bd3db055488e672d73a653989c6828b68685f98d6fc2b92734ceeb935f3f6c1  src/ai/catalog/load.rs
71c788047b38060ed2ce0b6410c8c767ef53f3c5fbb2e0aa18768e5d32a93deb  src/ai/catalog/audit.rs
4300921adec540f641964046bb59603da21d2a698bff0834734fc136958509d6  src/ai/http.rs
77c3d4da231cb4cf155405ee955914bd2121f0c17024880b306e3d34cf52b0ce  src/ai/mod.rs
a1e0111bbb59b4b5284ca497079e6d088d0a5814b2acb290087db64227ee80f0  request.txt
c56ad72dfd8453bff3848f47988086297fa76f07440dd03160f0d48d9f8e4774  patch.diff
b34f5a867bf7ee7f69629805c61b27bb75a06f38cf3a7d6768bc631cd0bfd9ad  results.txt
0d56096b3ed38ad453ab8140f27007290dad1964413e0d55ca6a9c0ebfaaf52d  deepseek.md
1ba3ead9ddf1483c5e4a920707fa802aba1180ab31bb8821baddf74c2728c668  kimi.md
```

## 评审后补充检查

外部回归 tests/catalog_composition.rs 对三个绑定逐个切换用户或项目来源，枚举 8 种组合，验证在端点各位置追加显式绑定均拒绝，向独立端点连续追加则保留原有项。第三条简写候选也必须出现。Codex 核对测试从公开行为断言，不依赖内部索引，未修改上述两份实现快照。单独 rustc 运行临时检查时相对数据路径与库搜索路径不符，改用工程集成测试后两项与针对性 Clippy 通过。

AI04-I2 追加复核。2026-12-26 UTC，DeepSeek 01:01:26–01:02:00、Kimi 01:01:26–01:04:05 均明确通过本次测试和脚本，无阻断，三方通过。采纳两方完整脚本复验建议，执行 sh scripts/check-ai.sh 退出 0，76 项测试通过，6 个示例均运行。live 无参未发请求。新组合测试固定内容只改变来源以单独核对来源隔离。Kimi 建议的异构数据已由同一组脚本的 model_layers 测试单独验证，包含不同地址、默认值、上游 ID 和上下文限制。此处为日常模块检查，干净全量复验仍须在交付前完成。

```text
96e95d7203f7f540179f83db877017f36f3bf32f56bee194690c4394798db9ab  tests/catalog_composition.rs
a3f36feaecc07896164168771ad7761adde1fcffaacf9193afc3f203084f4329  scripts/check-ai.sh
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
b8bf8afce5e8c98c46ed48fda32de7fea07fb013a35ac69fe911ebfa48ea452c  request.txt
83aef84e50c0cd80a0b987c0dd185793ec5379d277303023e6f875a33a9ef439  results.txt
753b76e9954866fa3380951ccd64b517e4610199bf76598d5049a1c1713e1ba5  deepseek.md
ea2dd0e5312f3c044a25c45c864c8cdcad5adbdf8cf514cc0c7c652066efc2d3  kimi.md
8d11f152e4e239fc49619ad3e49d166e80b4bd89138fb781c9b10b63e890000f  ../AI04-I1/module.log
```

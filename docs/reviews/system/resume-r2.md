# G01 · 第一次按完整清单接单

北京时间 2026-12-28，用户恢复 Goal，授权每次提交及时推送到 origin 的 rust/main。核对远程由 dd67b07ea 快进到 00a284021，再到 87c6fd64d。历史路线、评审包里的暂停与仅本地提交要求已由用户更新。只提交核过的本次变更，不强推。对照本机 lane/gui 的 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，相关文档和公开入口无本地差异。

## 工作树边界

按 [G01](../../work/05-release.md) 生成三表。本机 R2/G01-87c6fd64d 原件按下表查。前两表可用 git ls-tree -r 加提交号重建，按完整路径关联。截至 87c6fd64d，较原始树新增 1117 项，修改 81 项，无删除。该版本相对 00a284021 只增改规划文档和评审归档。

| 表 | 范围 | SHA-256 |
| --- | --- | --- |
| original.tsv | 4c08a6332 的 373 个对象 | e9763d041ef1c6057e6c7057540ab7fa00086223340a47aefe567ceb221e0484 |
| current.tsv | 87c6fd64d 的 1490 个对象 | 2b853eddb476dd5cd7c09510624e59a42d175988db1af1fbc89f5a4910e1fb4f |
| worktree.tsv | 1564 条，初步责任组、Git 对象或 SHA-256、相对路径 | ec8d54ec41c2f25a01be776f24f832cbaa139139bcd91be830170f09c3257845 |
| hr25.sha256 | HR25-I1 的 9 处已跟踪修改和 20 个新增文件 | 5fc398a7f8e51fbc39868286309ef0fedd2c805f15778f746a1174dcac32a244 |

第三表取本轮开始前已有内容。另记 54 个本地文档为 LOCAL，不带入提交。IDE、项目本地锁与检查配置共 7 项不读取内容、不交付。本轮新提案和原型按后续冻结清单单列。逐个旧决策到消费者的细分映射、其他包和全部回执核验尚未完成，G01、G02、G06 全表保持开放。

## 本批可独立核对的片段

| 负责人 | 从路径到任务 | 依赖、替换检验与未过项 |
| --- | --- | --- |
| /root/isolation | scripts/check-sdk.sh、QA02/03 → G05 → G07、G08 | 工程验证不依赖业务层。用相同消费者区分同名反行为库，实际库与程序均要查。历史 B2.1–7 逐个保留适用范围，正式入口和真实消费待验 |
| /root/catalog | src/ai/catalog.rs 与同名目录、data/models.json、scripts/readiness/tests/matrix.txt → G02 的 AI 片段、R01 → R02–04、U27 | 独立 AI 不引入 Agent、宿主或桌面。只读快照拥有身份，替换目录后保存的全名不得改指其他端点。同名歧义不代选。旧三方两轮重新打开。离线 SDK 验证不关闭账号和端侧选型 |
| /root/workspace | src/hosting/workspace/roots.rs 与 workspace.rs → G02 的 Hosting 片段、R17 文件入口 → R35、K34、U03 | 本地授权视图不能取代绑定根。独立 Hosting 不引入 Production，文件入口与带命令入口共用根核对与释放。重审两者组合，实际项目登记、命令和跨进程重开另验 |
| /root | src/harness/model_input、tests/invocation_*、examples/invocation_recovery → R28、R29 → K24、U08、U11 | 逐文件核实 HR25-I1/tree 与 29 项同字节，base.txt 为 00a284021。保留 tree、consumer 及失败和度量记录。R28 未放行，不把既有 I1 当作已审，不提交候选。仍须核双根查证、交还失败和真实副作用未回执 |

只对本批声明的局部契约分别判定。G02 按独立消费、替换或同一约束下的第二宿主、误引上层被拒三项取证，未验证的部分继续保持待核。全表进度按[实施清单](../../work/README.md)和[逐包台账](../README.md)回查。

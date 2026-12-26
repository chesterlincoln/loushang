# 完整产品重新评审与交付记录

> **评审方式变更**　自 AI16-D1 重新送审起遵循 [AGENTS.md](../../AGENTS.md) 临时指令，Codex 与两个新建的独立 agent 完成评审。记录实际身份、同一快照摘要和各方结论。中断尝试单独保留。历史已完成的评审不改名，未经用户明确指示不恢复外部调用。

[持续目标](../GOAL.md) · [产品能力](../PRODUCT.md) · [状态](../STATUS.md)

以 2bb906bb1 为历史分界。原来的评审结论不自动转为本轮通过。表中每行须逐项核实设计、实现、测试、示例、使用文档、真实任务及各轮专家意见。明确记录来源、范围、尝试、修订和复验。未闭合项进入开发，重审结束后继续推进实现和交付。

[并行模块与汇合条件](parallel.md) · [用户工作差距](../baseline/system/practice.md) · [上游职责核查](../baseline/system/upstream-scopes.md)

| 范围 | 重审与实践核对 | 设计 | 正式实现及实操 |
| --- | --- | --- | --- |
| [整体架构与公共协议](system/r2.md) | 事实归属、层间依赖、可演进性与装配 | SYS.1–3 通过 | 七组分层及共同协议通过，真实消费者与 SYS.4 待验 |
| [Foundation](foundation/json.md) | 有界 JSON 值、跨层观察与诊断 | F01 通过 | F01 通过，消费者和诊断待验 |
| [AI](ai/README.md) | 身份、来源、调用、协议、流、成本、认证与上下文隔离 | SDK、AI27 通过 | [SDK](ai/26-package.md)和[发送前输入核对](ai/27-input.md)通过，待 P01.3、P07、P08 和产品实测 |
| [Agent](agent/r2-loop.md) | 唯一循环、流事件、控制、连续输入、取消与执行次数 | AG01–05 通过 | [连续输入](agent/inputs.md)、[运行观察](agent/observation.md)、[独立 SDK 和角色交接](agent/package.md)及[等待与结清](agent/wait.md)通过，真实执行者、并发差异与持久宿主待验 |
| Harness | 会话、上下文、权限、运行、子任务与恢复 | H01-R2a、H02–03-R2、H04–10、HIN01、H02b、HC01–02、HM01–04 通过 | [只读核对](harness/inspection.md)、[有效写者](harness/writer.md)、[占用释放](harness/release.md)、[执行方确认](harness/settlement.md)、[发现与选择](harness/discovery.md)、[标题操作](harness/naming.md)、[核实后接管](harness/resume.md)、[脱敏导出](harness/export.md)、[只新建](harness/creation.md)、[分支](harness/branches.md)、[连续输入受理](harness/queue.md)、[清理收尾](harness/retirement.md)、[上下文装配](harness/packing.md)、[单批缩减](harness/reduction.md)、[采样绑定](harness/sampling.md)、[输入核对](harness/model-input.md)、[增量归档](harness/input-archive.md)和[本机确认](harness/input-journal.md)通过，传输前确认、持久关联与治理待验 |
| Hosting | 访问范围、进程、隔离、真实项目命令与文件冲突 | HOST01–07 通过 | [命令持有与回收](hosting/lifetime.md)、[工作区身份与并发写入](hosting/identity.md)、[局部 Git 差异](hosting/git.md)、[只读查找](hosting/discovery.md)、[精准编辑](hosting/edit.md)、[单文件新建](hosting/create.md)和[错误分类](hosting/read-fault.md)通过，真实仓库联调待验 |
| 能力与插件 | 装配、授权、资源、真正的贡献、更新与释放 | PL01-R2a、PL02、PL02-H.1、PL03–05 通过 | [本地发现和预检](plugins/manifest.md)、[声明整组发布](plugins/assembly.md)、[只读别名宿主](plugins/host.md)、[受信同步实例](plugins/instances.md)、[提示与 Skill](plugins/resources.md)和[原生 Skill 发现](plugins/skills.md)通过，服务接入与异步资源回收待验 |
| Goal、Method、HarnessWork | 规划、调整、事实、交付与重建 | M01、HW01–05、GO01–02 通过 | [方法静态编译](method/definition.md)、[工作受理与引用](harnesswork/ledger.md)、[首批规划](goal/planning.md)、[尝试与检查](harnesswork/attempts.md)、[派发与终局](harnesswork/lifecycle.md)、[多批目标](goal/series.md)、[只读重建](harnesswork/rebuild.md)和[单工作保管](harnesswork/custody.md)通过，持久写者恢复与真实产品干预待验 |
| Production/Coding | 领域角色、仓库工作与验收、独立产品复用 | 待审 | 待审 |
| AppHost 与服务 | 产品选择、命令、状态、订阅、生命周期和接管 | 待审 | 待审 |
| CLI、TUI、Web、桌面 GUI | 各端单列真实任务，切端与异常恢复 | 待审 | 待审 |
| 工程与交付 | 独立调用、依赖、安装、变更兼容、CI 和整体验收 | 待审 | 待审 |

## R2 每轮如何判定

按[覆盖清单](coverage.md)为每个节点在本目录对应模块下记录以下内容。上表只作导航。设计、实现和终审分别记录，严禁相互借用结论。

- **对象与依据**　节点编号、责任包、契约版本、上游路径与提交、Rust 设计与差异、用户实践缺口、消费者、验收任务、测试、示例及未决项。
- **独立输入**　先留存 Codex 自评。DeepSeek 和 Kimi 经各自 MCP 分别接收同一组材料和问题，不含任何一方意见。三方均按 AGENTS.md 五个视角审查，界面另查交互与视觉。已提交材料列提交与路径，其他材料和验证结果列 SHA-256。
- **逐次尝试**　记录轮次、快照、评审方、时间、输入摘要、实际返回或错误、覆盖与缺失、阻断项及结论。脱敏后保留可回查的请求和回执或对应归档位置与摘要。不虚构服务端元数据。仅有转述、缺回执、停止、失败、超时、截断、覆盖不全、含糊或附未决条件均记未通过。
- **重试与分片**　原快照重试不覆盖失败记录。连续失败时检查材料与服务，必要时按同一清单拆分。逐片核对原件、分片与三方覆盖并集，另送跨片关系及合并结果确认。更换材料必须标新版本并让三方复核。仍无法完成时保留阻断和恢复入口，转做无依赖工作，禁止换评审方或按多数通过。
- **处理与复验**　逐项记录意见、依据、采纳或不采纳理由、修订、复验命令与结果。有效阻断不得以延期销项。分歧须核实后交回确认。只有三方针对同版完整范围明确通过且无未闭合问题，才能通过该轮。每次恢复列明当前阶段、最近证据、待联调消费者和下一动作。

## 历史证据审计

对 2bb906bb1 的 docs/reviews 中 137 个送审标识与本次工作会话保留的工具返回值逐一配对。DeepSeek 均有文本返回。Kimi 有 102 份文本、32 个超时、3 个 HTTP 500。统计按标识保留的返回值，不是全部请求次数，也不把有文本当成评审通过。以往部分重试仅在文档里有摘要，未覆盖保存的失败返回。不能据此断言所有重试失败，也不能据此证明每份原材料均已获同版本完整复核。模型服务中断与产品运行时的账户配额是两件事。

以下为保留错误返回的 35 组。每项所属模块进入全量重审，其余有文本的模块也须重审。旧版的分组编号沿用原档，不与新产品编号混用。

| 原送审标识 | Kimi 记录 |
| --- | --- |
| `Agent01-I` | HTTP 500 |
| `AI01-D` | 超时 |
| `AI01-I` | 超时 |
| `AI02-D2` | 超时 |
| `AI02-Ib` | 超时 |
| `AI02-Ib1` | 超时 |
| `AI02-Ib2` | 超时 |
| `AI02-Ib5` | HTTP 500 |
| `AI03-Ia` | 超时 |
| `AI03-Ic` | HTTP 500 |
| `AI03-I2c` | 超时 |
| `H01-D` | 超时 |
| `H01-D2` | 超时 |
| `H01-D3a` | 超时 |
| `H01-I` | 超时 |
| `H01-I2a` | 超时 |
| `H01-I2b` | 超时 |
| `H02-D` | 超时 |
| `H02-D2` | 超时 |
| `H02-D3` | 超时 |
| `H02-D4a` | 超时 |
| `H02-D5` | 超时 |
| `H02-I1` | 超时 |
| `H02-I3` | 超时 |
| `W01-D2` | 超时 |
| `W01-I` | 超时 |
| `W01-I2a` | 超时 |
| `W01-I2b` | 超时 |
| `W01-R-fs2` | 超时 |
| `W01-R-proc` | 超时 |
| `P01-D` | 超时 |
| `P01-I` | 超时 |
| `P01-R-plugins` | 超时 |
| `C01-D1` | 超时 |
| `A1` | 超时 |

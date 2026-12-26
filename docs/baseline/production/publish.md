# CP01 · 给 Coding 会话发布可用的工具集

[产品基准](README.md) · C-01（本地资料 `docs/remediation/05-production.md`） · [候选契约](../../proposals/coding-publish.md)

使用者是手持当前会话写权的装配者。用户想增加几组读取别名，仍能用可写工具和验收命令。装配者要在切换前知道完整请求是否容得下，冲突来自哪一份声明，旧请求还能否完成。评审员只应得到角色和工作范围共同允许的操作。此处验证 P04.1–2 的工具发布切面，角色定义、权限服务和完整插件生命周期另有责任人。

## B1　上游确认的归属

核对 zhnt/loushang 的 lane/gui 工作树与提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，以下路径均相对该提交的 docs/internals。仅使用公开文档，没有查阅 Python 源码、测试或示例。

| 文档位置 | 依据和影响 |
| --- | --- |
| strategy/strategy.md §独特价值、glossary/loushang-product.md §Coding Product | 工具选择服务于可治理的工作。Coding 决定领域默认工具，文件与执行机制由共用层拥有。 |
| architecture/architecture-overview.md §Current top-level scope ownership、architecture/subsystem.md §Nested Architecture Scopes、architecture/coding/README.md §Current | 产品做组合和策略选择，Harness 管批准、资源与会话，Agent 独有执行循环，AI 判定请求。不能把模型适配反向移入通用插件注册表。 |
| architecture/harness/key-designs/session-tool-pack-binding-convergence.md §关键决定 | 已接受的设计把定义和名称核对归领域投影，注册、撤下和代次归原有机制。定义生成不能自行批准贡献。 |
| architecture/harness/key-designs/plugin-session-lifecycle-convergence.md §Current 及职责划分 | 选取、信任和默认策略与会话成员关系分开。保留原权威，旧决定不可覆盖当前停用意图。 |

文档报告的 Python 实施进度未独立运行验证。上述材料未规定三内置签名、128 总数、供应商限制或 Rust 审批载体。共同建议是将每次实际提供的签名、来源与执行代次核对，保留原会话与执行权边界。具体数量、配置和传输格式不据此在两版间互认。

## B2　Rust 已知行为与待核实差距

对照 `1ea8fcbeedc01813feb72a44d4d81d6a544acf68`，下列结论分清历史实验、静态依据与本次待测行为。

1. M3（本地资料 `docs/package-audit/probes.md`） 的 assembly_limit 给三个内置加四份 v1 别名。125 个别名可过离线请求，126 和 128 个到请求时才失败。该实验使用手动注册，未执行工具。[Coding](../../../src/production/coding.rs) 的 signatures 生成受信签名，手动路径过滤未知操作，未统一在整组切换前核算当前角色和模型限制。
2. [PL02](../../design/plugins/02-assembly.md) 已能拒绝重名、缺依赖、许可混用并在提交前拒绝整个候选。[PL02-H.1](../../design/plugins/03-host.md) 的 Pending::publish 已在只读宿主按 128 检查，另有实际文件调用。该检查最多收集 129 个签名，无法区分总数 129 和 131。角色与范围过滤、模型另有限额、按来源诊断与所有调用入口的一致性仍待核对。不得把 M3 概括成所有入口都无预算检查。
3. [AI12](../../design/ai/12-tools.md) 与 src/ai/invoke/validate.rs 的 Request::preflight 验证签名、工具能力及输入。Model 的 Capabilities 有 tool_use，未声明每模型工具数；装配者提供更窄的上限只模拟已核准的绑定约束，不能声称已发现真实供应商限额。发送前仍需用真实输入、选项和适配器检验。
4. AI-02（本地资料 `docs/remediation/01-ai.md`）、H-06（本地资料 `docs/remediation/03-harness.md`） 是 C-01 汇合硬前置。两者的完整接入均未在本次确立。[PL08](../../reviews/plugins/generation.md) 在途查询设计仍未通过。本次独立原型同步读取一个已授权文件，无插件进程或跨代异步查询。即使原型成立，发布路径、会话治理和资源回收仍须真实集成复验。

## B3　反例

- 完整四份候选、三内置，在同一绑定下依次核对 128、129、131。每次拒绝需能定位原清单、贡献数和实际数量。保留的旧组必须真能读取文件。减少一份后重算，在新一代拒绝旧句柄与旧批准；同文重载重复验证。
- 对同名、未批准、模型不支持、限额下调、角色或范围缩小、最后一刻取消和已发生的撤权分别核对。不允许借失败回退恢复已撤销的执行权。先以最小静态装配隔离检验，再回到真实会话、审批与多端联调。

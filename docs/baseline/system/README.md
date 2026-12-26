# 系统基准与取舍

[上游目录与嵌套职责](upstream-scopes.md) · [产品与能力术语](product-terms.md) · [工作路径与差距](practice.md)

依据 [zhnt/loushang 快照 lane/gui 0ab5bc1c26d9](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，以下路径相对该版本的 `docs/internals/`。只据产品文档和协议判断设计意图。相关设计状态不能证明 Rust 已实现或两版兼容。

| 上游材料 | 需要保留的语义 | Rust V1 的取舍 |
| --- | --- | --- |
| `strategy/strategy.md`、`glossary/loushang-product.md` | 复杂工作要能组织、运行、治理、验证和交付。产品决定领域语义，插件有条件地提供能力 | 用一次有修改、有验证、有交付证据的仓库任务检验完整链路 |
| `architecture/architecture-overview.md`、`architecture/subsystem.md`、`architecture/coding/README.md` | 上游 Coding 还负责部分终端装配。会话、执行事件、履约事实各有归属 | 拆开领域产品与四端装配，复用同一服务契约。保留独立的运行状态与工作结果 |
| `architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` | 已接受并落地的单循环，Harness 通过端口提供策略 | 采用单循环，借鉴 [Pi](https://github.com/earendil-works/pi/tree/main/packages/agent) 的工具边界和 [DSH](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/architecture.md) 的可撤销注册。避免插件替换执行状态机 |
| `architecture/decisions/accepted/` 下 ARD-004、005、019、022 | 恢复历史与当前授权分离。会话正文有独立归属。运行方负责进程回收。上游恢复及履约留存决策含部分实现 | 从新 Rust 会话开始验证读写、取消和不确定结果，先不迁移 Python 历史 |
| `architecture/apphost/README.md`、`architecture/appserver/README.md`、`architecture/appservice/README.md` | 装配、传输和托管会话协调分别负责 | 本地优先，共享操作语义，不要求本期复刻 Python 的所有托管拓扑与协议格式 |

## 相对本仓库摘编的变化

[摘编](../../references/README.md)固定于 a52b07cee197。对两版上述路径和决策目录做文档差异核对。本次依据用户指定的 lane/gui 核对术语表、系统职责、AI 目录和 GUI 会话约束。此前 main 分支参考过的 ARD-023 至 026 不在本次基准中，不作为 V1 依据。Rust 保留声明与授权分离、显式选择和失败清理，旧版迁移细节不作为新产品要求。完整插件 V3 提案仍需逐项判断。

[AI 能力清单](../ai/README.md)单列目录和协议。后续每个模块从相应的原始文档补充能力差距和验收，不从旧测试及示例反推。

## 从单项修复到完整产品

基于同一 lane/gui 提交的 `architecture/`。在 2bb906bb1 的 Rust 上逐项核对。以用户可以反复使用的复杂工作为单位，不以包名存在或单次合成任务判断完成。

| 上游依据 | 用户所需的机制 | Rust 1.3 的不足 |
| --- | --- | --- |
| ai/domain-model.md、ai/ARD-003-core-freeze-contract.md | 目录与完整调用对象分离，配置来源有优先级。已选端点全程一致 | 只能追加不冲突的身份。SDK 可传入外部目录，应用只装配内置模型 |
| agent/ARD-001-agent-harness-and-product-adapters.md、decisions/ARD-001-agent-loop-ownership-and-extension-shape.md | 唯一循环、上下文与工具扩展端口、运行中控制 | 仅提供有界串行运行和中止，宿主无法有效组织持续多轮输入 |
| harness/capability-dependency-and-mount-lifecycle.md、harness/multiagent/child-session-composition.md | 按作用域装配、依赖检查、事务回滚、子角色权限和清理 | 只有每会话声明别名和固定产品，缺资源、能力包、子执行的生命周期 |
| method/README.md、harnesswork/README.md、goal-method-work/README.md、decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md | 可替换的工作契约、目标规划和调整、履约事件与可追读的结果 | repair.v1 常量及单轮投影不足以表达跨会话目标、计划和交付 |
| coding/README.md、harness/workspace-tool-pack-boundary.md | 产品定义角色、仓库工具、工作区、验证、诊断与协作 | 用户必须预知涉及的文件和验证命令，不能日常处理未定位的问题或新增功能 |
| apphost/README.md、appservice/README.md、hosted-session-commands.md、gui-session-capabilities.md | 工作区与会话发现、选择模型、管理工具和权限、压缩、扩展、目标、诊断 | 仅单会话启动，重开依赖相同参数，四端操作过窄 |

current-target-gap-ledger.md 明确区分已接受约束和未来候选。保留可核实的历史、当前重新授权及跨层事实归属。不把未决定的跨主机部署、自动崩溃重放或工作流脚本引擎当作现成能力。通用多产品能力用独立测试产品检验，首个交付的领域产品仍为 Coding。

## R2 重新核对 · SYS

上游工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，docs/internals 无本地改动。以 strategy/strategy、glossary/loushang-product、architecture/architecture-overview、architecture/subsystem 和 accepted/ARD-019 对照 Rust `78cf31b6a`。上游系统总览和职责标注部分实现。下表按承诺的行为核对，不推定 Python 已具备所有设计能力。

| 用户操作与权威来源 | 现行 Rust 证据 | 必须补验或修正 |
| --- | --- | --- |
| 选择模型。目录解释有效配置，授权取决于工作区、目的地与当次操作 | ai/catalog.rs 的 ModelId 只表达名称，harness::Binding.model 为字符串，ai/http.rs 的适配器按若干字段匹配 | P01.1 分开名称、来源和实际配置。P01.3、P03.2 与 P07.1 分别验证历史隔离、权限和实际装配。恢复相同名称不能证明授权仍有效 |
| 发起工作。Agent 唯一驱动模型与工具，Harness 决定是否允许执行 | agent 引用 AI，harness/runtime.rs 复用 Agent，governance::Product 提供请求与执行端口 | P02/P03 检查补充输入、暂停、断流、冲突与状态恢复。恢复历史不能触发执行。工具意图已提交但结果未知时必须停在待核实 |
| 查证进展。Transcript/Blob 持有正文，工作记录拥有操作、必要依据和结果。运行时展示增量不改写二者 | harness/work.rs 只有四种阶段和单次投影。production/coding.rs 的 project 从会话结果解析 repair.v1，遇到 Begin 重置投影 | P05 要能跨轮次保留同一工作身份，按来源引用已提交证据，不能复制正文形成第二个权威。P06 只提供领域判据。模型消息、检查进程成功或用户核对均不能单独证明交付 |
| 换端接管。宿主协调写者和观察者，各端只呈现服务状态 | apphost/service.rs 从当前产品获取 work，apphost/mod.rs 返回视图。原型只演示单用户恢复 | P07/P08 实验断连、旧写者、过期审批、重连重放和证据不可读。投影无法核实需明确显示未知，不能显示历史成功 |
| 查事实。来源系统拥有原始信息，派生视图应注明来源和新鲜度 | 当前 Coding 契约无独立本体存储 | SYS 与 P05 区分源事实和派生状态。V1 不从 Python 的候选方案自动引入独立数据库。任何依赖事实的判断须能回查版本并检测过期 |

复跑 [旧原型](../../../prototypes/coding/README.md) 的测试和用户示例，5 项通过，能重现拒绝、另行审批、重开后审批失效、操作结果未知时停止，以及核实后另行验证。该原型只包含内存中的一项修复。没有证明跨目标身份、会话与履约关联、进程中断或真实持久化。旧 A1 的失败记录仍须由新审查覆盖。

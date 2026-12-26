# Python 版设计参考

当前研发参考 [lane/gui 基准](../baseline/system/README.md)。本目录为历史摘编，基准为 [zhnt/loushang 的 a52b07cee197 提交](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b)。各篇按设计主题摘编并链接到该版本原文。摘编保留部分原章节编号。已接受的设计目标可能尚未实现，按项目规范以指定版本设计原文和公开协议核对，不参考 Python 测试和示例。Rust 版已确认的设计见[正式设计](../design/README.md)。

本目录共 183 篇，正文以中文为主。英文标识、代码块和图中标签按原文保留。其中标有“机器辅助翻译”的 124 篇均已对照译前摘编校对，重点核对职责归属、准入条件、执行顺序和异常处理。全文经过程序检查，尚未逐句人工审定。核对职责归属、否定条件、失败语义或接口细节时，请对照[译前摘编](https://github.com/chesterlincoln/loushang/tree/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs)及各篇链接的上游原文。

## 阅读入口

[子系统职责](loushang-python/docs/internals/architecture/subsystem.md)和[关系图](loushang-python/docs/internals/architecture/subsystem-diagram.md)用于定位模块。接口和数据格式以各模块的现行设计为准，跨模块约束见下方已接受的决策。

- **产品与架构**　[产品定位](loushang-python/docs/internals/strategy/strategy.md) · [中文术语](loushang-python/docs/internals/glossary/loushang-product-zh.md) · [术语详解](loushang-python/docs/internals/glossary/loushang-product.md) · [架构原则](loushang-python/docs/internals/architecture/loushang-architecture-principles.md) · [架构总览](loushang-python/docs/internals/architecture/architecture-overview.md)
- **模型与执行**　[AI 领域模型](loushang-python/docs/internals/architecture/ai/domain-model.md) · [公开接口](loushang-python/docs/internals/architecture/ai/loushang-ai-public-api-design.md) · [认证](loushang-python/docs/auth/oauth.md) · [Agent](loushang-python/docs/internals/architecture/agent/README.md) · [Harness](loushang-python/docs/internals/architecture/harness/README.md) · [能力图与职责](loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [多 Agent](loushang-python/docs/internals/architecture/harness/multiagent/README.md) · [插件](loushang-python/docs/internals/architecture/harness/plugin/architecture.md)
- **工作与产品**　[Method](loushang-python/docs/internals/architecture/method/README.md) · [HarnessWork](loushang-python/docs/internals/architecture/harnesswork/README.md) · [Goal](loushang-python/docs/internals/architecture/harnesswork/goal/README.md) · [Goal 与 Work 协作](loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [Ontology](loushang-python/docs/internals/architecture/ontology/README.md) · [状态归属](loushang-python/docs/internals/architecture/ontology/ARD-003-declared-state-authority-and-multi-source-materialization.md) · [Coding](loushang-python/docs/internals/architecture/coding/README.md)
- **托管与通信**　[Hosting](loushang-python/docs/internals/architecture/hosting/README.md) · [AppHost](loushang-python/docs/internals/architecture/apphost/README.md) · [AppService](loushang-python/docs/internals/architecture/appservice/README.md) · [AppServer](loushang-python/docs/internals/architecture/appserver/README.md) · [协议 Schema](loushang-python/docs/internals/architecture/appserver/app-protocol-v1.schema.json) · [Channel](loushang-python/docs/internals/architecture/channel/README.md)
- **交互**　[TUI](loushang-python/docs/internals/architecture/tui/README.md) · [HarnessTUI](loushang-python/docs/internals/architecture/harnesstui/README.md) · [GUI 规范](loushang-python/docs/internals/architecture/gui-ui-guidelines.md) · [Web 宿主接口](loushang-python/docs/internals/architecture/gui-web-host-interface.md)

## 关键设计边界

- Product 选择工作方法并绑定执行。HarnessWork 记录工作事实。[Work 留存](loushang-python/docs/internals/architecture/harnesswork/key-designs/fact-retention-replay.md)和[会话引用](loushang-python/docs/internals/architecture/harnesswork/key-designs/transcript-references.md)规定各自的存储职责。
- Ontology 的[存储端口](loushang-python/docs/internals/architecture/ontology/ARD-002-ports-and-immutable-projections.md)、[SQLite v3 格式](loushang-python/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md)与[写入规则](loushang-python/docs/internals/architecture/ontology/ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md)分别定义接口、存储和状态修改权限。

## 已接受的跨模块决策

- [ARD-001　ARD-001 · Agent 循环的归属和扩展方式](loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)
- [ARD-002　ARD-002 · Hosting 的架构位置与职责](loushang-python/docs/internals/architecture/decisions/ARD-002-hosting-top-level-placement.md)
- [ARD-003　ARD-003 · AppHost 的架构位置与接口边界](loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md)
- [ARD-004　ARD-004 · 区分会话历史读取和当前执行授权](loushang-python/docs/internals/architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md)
- [ARD-005　ARD-005 · 恢复会话后随首条用户消息提交运行时绑定](loushang-python/docs/internals/architecture/decisions/accepted/ARD-005-resume-continuation-commit.md)
- [ARD-006　ARD-006 · 在同一产品绑定内管理托管会话恢复与准入](loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)
- [ARD-007　ARD-007 · 通过原始日志关联会话恢复产生的副作用](loushang-python/docs/internals/architecture/decisions/accepted/ARD-007-resume-native-effect-correlation.md)
- [ARD-008　ARD-008 · 升级时保持工作区兼容](loushang-python/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md)
- [ARD-009　ARD-009 · 通过终端适配器统一加载阶段的输入处理](loushang-python/docs/internals/architecture/decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)
- [ARD-019　Work 事实留存与 Transcript 共享边界](loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)
- [ARD-020　托管 Goal 的预算责任与观察层次](loushang-python/docs/internals/architecture/decisions/accepted/ARD-020-hosted-goal-budget-and-observation.md)
- [ARD-021　ARD-021 · 限制技能发现范围并安全选择技能](loushang-python/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md)
- [ARD-022　进程内与托管 Session 的命令执行生命周期](loushang-python/docs/internals/architecture/decisions/accepted/ARD-022-command-execution-lifetime.md)

## 来源与授权

摘编自 [Loushang](https://github.com/zhnt/loushang)，保留上游的 [LICENSE](loushang-python/LICENSE)、[NOTICE](loushang-python/NOTICE)、[THIRD_PARTY_NOTICES.md](loushang-python/THIRD_PARTY_NOTICES.md)。

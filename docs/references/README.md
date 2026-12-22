# Python 版设计参考

基准为 [zhnt/loushang 的 a52b07cee197 提交](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b)。各篇按设计主题摘编，篇首链接到该版本原文。已接受的设计目标可能尚未实现，核对实际行为时以同一版本的源码和测试为准。Rust 版已确认的设计见[正式设计](../design/README.md)。

## 阅读入口

- **产品与架构**　[产品定位](loushang-python/docs/internals/strategy/strategy.md) · [中文术语](loushang-python/docs/internals/glossary/loushang-product-zh.md) · [英文术语](loushang-python/docs/internals/glossary/loushang-product.md) · [架构原则](loushang-python/docs/internals/architecture/loushang-architecture-principles.md) · [架构总览](loushang-python/docs/internals/architecture/architecture-overview.md) · [子系统职责](loushang-python/docs/internals/architecture/subsystem.md) · [子系统关系图](loushang-python/docs/internals/architecture/subsystem-diagram.md)
- **模型与执行**　[AI 领域模型](loushang-python/docs/internals/architecture/ai/domain-model.md) · [公开接口](loushang-python/docs/internals/architecture/ai/loushang-ai-public-api-design.md) · [认证](loushang-python/docs/auth/oauth.md) · [Agent](loushang-python/docs/internals/architecture/agent/README.md) · [Harness](loushang-python/docs/internals/architecture/harness/README.md) · [多 Agent](loushang-python/docs/internals/architecture/harness/multiagent/README.md) · [插件](loushang-python/docs/internals/architecture/harness/plugin/architecture.md)
- **工作与产品**　[Method](loushang-python/docs/internals/architecture/method/README.md) · [HarnessWork](loushang-python/docs/internals/architecture/harnesswork/README.md) · [Goal](loushang-python/docs/internals/architecture/harnesswork/goal/README.md) · [Goal 与 Work 协作](loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [Ontology](loushang-python/docs/internals/architecture/ontology/README.md) · [Coding](loushang-python/docs/internals/architecture/coding/README.md)
- **托管与通信**　[Hosting](loushang-python/docs/internals/architecture/hosting/README.md) · [AppHost](loushang-python/docs/internals/architecture/apphost/README.md) · [AppService](loushang-python/docs/internals/architecture/appservice/README.md) · [AppServer](loushang-python/docs/internals/architecture/appserver/README.md) · [协议 Schema](loushang-python/docs/internals/architecture/appserver/app-protocol-v1.schema.json) · [Channel](loushang-python/docs/internals/architecture/channel/README.md)
- **交互**　[TUI](loushang-python/docs/internals/architecture/tui/README.md) · [HarnessTUI](loushang-python/docs/internals/architecture/harnesstui/README.md) · [GUI 规范](loushang-python/docs/internals/architecture/gui-ui-guidelines.md) · [Web 宿主接口](loushang-python/docs/internals/architecture/gui-web-host-interface.md)

## 已接受的跨模块决策

- [ARD-001　Agent Loop Ownership And Extension Shape](loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)
- [ARD-002　Hosting Top-Level Placement And Scope](loushang-python/docs/internals/architecture/decisions/ARD-002-hosting-top-level-placement.md)
- [ARD-003　AppHost Top-Level Placement And Contract Boundary](loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md)
- [ARD-004　Separate Resume History From Current Execution Authority](loushang-python/docs/internals/architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md)
- [ARD-005　Commit Resume Binding With The First User Message](loushang-python/docs/internals/architecture/decisions/accepted/ARD-005-resume-continuation-commit.md)
- [ARD-006　Keep Hosted Resume Readiness Inside One Product Binding](loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)
- [ARD-007　Correlate Resume Effects In Their Original Journals](loushang-python/docs/internals/architecture/decisions/accepted/ARD-007-resume-native-effect-correlation.md)
- [ARD-008　Preserve Workspace Compatibility Across Upgrades](loushang-python/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md)
- [ARD-009　Unify Loading Input Behind Terminal Adapters](loushang-python/docs/internals/architecture/decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)
- [ARD-019　Work 事实留存与 Transcript 共享边界](loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)
- [ARD-020　托管 Goal 的预算责任与观察层次](loushang-python/docs/internals/architecture/decisions/accepted/ARD-020-hosted-goal-budget-and-observation.md)
- [ARD-021　Bounded Skill Discovery And Safe Selection](loushang-python/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md)
- [ARD-022　进程内与托管 Session 的命令执行生命周期](loushang-python/docs/internals/architecture/decisions/accepted/ARD-022-command-execution-lifetime.md)

## 来源与授权

摘编自 [Loushang](https://github.com/zhnt/loushang)，保留上游的 [LICENSE](loushang-python/LICENSE)、[NOTICE](loushang-python/NOTICE)、[THIRD_PARTY_NOTICES.md](loushang-python/THIRD_PARTY_NOTICES.md)。

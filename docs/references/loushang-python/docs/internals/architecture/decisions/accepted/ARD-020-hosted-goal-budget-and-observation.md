# ARD-020：托管 Goal 的预算责任与观察层次

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-020-hosted-goal-budget-and-observation.md)

## 背景与驱动

现有托管Goal复用原Session和Goal/Work，但真实小任务在120秒业务截止前只完成规划、实施；模型预算投影未包含托管更严限额，频繁进度查询又进入完整业务复核。用户要求先设计预算与观察专项并评审，再讨论实施。

这是Product限额、同进程客户端观察语义与原Work状态消费方式的组合问题，不需要迁移GoalController、增设执行器或复制用量/事实账本。既有[ARD-019](../accepted/ARD-019-work-facts-and-transcript-sharing.md)继续约束Work事实与Transcript内容来源；本决定不选择新的记录粒度。

## 候选决定

1. Coding Product配置有界任务的有效预算，原PlanningCallAllowance与GoalInvocation分别执行调用约束和时限；静态配置与模型材料通过原Goal/Transcript留证，不新设账本。repository允许显式有限T与收尾R，原calculator缺省/上限保持。
2. AppService新增可选progress，保留原query/wait的完整语义。progress复用原DTO与Goal/Work状态，明确validity=not_checked，不以完成记录等同当前验收。
3. 权限、取消、recording和资源寿命沿原owner；跨await重新核验，截止后沿原settle处理。进度不读外部材料、不回放内容历史、不创建新状态权威。
4. 先验证有限profile的调用边界与复杂度。流式事实选择、跨进程恢复、远程wire、通用预算/性能缓存不进入本决定。

用户于2026-11-02在阅读R1与三项核心决定后回复“同意，继续”，接受上述增量并授权推进。HG-001/HG-002其余合同保持有效。具体字段、竞争结果、兼容和验证见专项，避免两份规范互相漂移。

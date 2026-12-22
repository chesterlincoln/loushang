# ARD-020：托管 Goal 的预算责任与观察层次

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-020-hosted-goal-budget-and-observation.md)

## 预算与观察

[托管 Goal 预算与进度](../../coding/key-designs/hosted-goal-budget-observation.md)规定具体字段与兼容行为。Work 记录和读取遵循 [ARD-019](ARD-019-work-facts-and-transcript-sharing.md)。

1. Coding Product配置有界任务的有效预算，原PlanningCallAllowance与GoalInvocation分别执行调用约束和时限；静态配置与模型材料通过原Goal/Transcript留证，不新设账本。repository允许显式有限T与收尾R，原calculator缺省/上限保持。
2. AppService新增可选progress，保留原query/wait的完整语义。progress复用原DTO与Goal/Work状态，明确validity=not_checked，不以完成记录等同当前验收。
3. 权限、取消、recording和资源寿命沿原owner；跨await重新核验，截止后沿原settle处理。进度不读外部材料、不回放内容历史、不创建新状态权威。
4. 范围限定于同进程托管任务。跨进程恢复、远程通信、通用预算缓存和流式事实选择不属于本合同。

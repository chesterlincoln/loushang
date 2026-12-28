# 01 产品定位与目标

Loushang 是面向复杂工作的运行与交付系统。它帮助人和 Agent 围绕一个目标组织工作，控制执行过程，保留证据，并据此判断交付结果是否符合要求。

## 从一次修复看产品价值

开发者请 Agent 修复一组失败的测试。第一次运行确认了三个失败用例，第二次运行修改了代码。此时开发者关心三个问题。

- 修改覆盖了哪些失败用例，还有哪些没有处理？
- 复验时应使用哪一版代码、核对哪些要求？
- 如果现在退出，下一次接手的人能从哪里继续？

对话记录能说明双方说过什么。要回答这些问题，系统还要保留执行记录、交付物引用和复验结果。若复验前要求发生变化，旧结果仍有查阅价值，同一目标也要按更新后的要求重新核验证据。

## 系统承担的工作

| 使用者 | 要解决的问题 | 系统提供的依据 |
| --- | --- | --- |
| 提出任务的人 | 说明目标，判断何时可以交付 | 当前要求、结果、未满足项及相关证据 |
| 执行者与协作者 | 理解分工，在允许的范围内继续工作 | 工作方法、上下文、可用工具及授权范围 |
| 复核者 | 解释结果从何而来，出错后定位影响 | 工作记录、操作结果和交付物引用 |

这些是同一项工作中的角色，一个人可以兼任。它们不规定账号类型或权限等级。

## 使用范围

普通问答可以只使用会话。需要明确步骤时，产品可以选用工作方法。需要跟踪交付时，再按工作项记录执行事实，必要时由目标（Goal）协调多次推进。使用者无需在开始对话前定义完整工作计划。

下文以编程产品 Coding 为例。测试结果由谁解释、哪些修改满足交付要求，取决于具体领域。Loushang 提供可重复使用的执行、记录和控制机制，领域判断由产品保留。

**设计依据**　[产品战略](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/strategy/strategy.md) · [目标推进示例](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [架构总览](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md)

---

[目录](00_index.md)　·　[使用场景与系统边界 →](02_system_context.md)

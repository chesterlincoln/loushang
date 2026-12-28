# 20 目标推进与工作验收

假设用户要求“修复本次提交中失败的三个用例，并提交同范围复验结果”。Goal 持有当前要求及其版本。每次推进都要知道已获得哪些证据、还有什么条件未满足。

## 从首次验证到验收

| 批次 | 执行与记录 | 何时进入下一步 |
| --- | --- | --- |
| 验证 | 验证 Work 关联代码版本和三个失败用例 | 有可解释的失败证据，才派发对应修复 |
| 修复 | 修复 Work 记录改动与所针对的失败 | 修改已交付，仍需以新版本复验 |
| 复验 | 新的验证 Work 检查同一组要求 | 产品核对范围和材料，Goal 检查要求版本与完成前提 |
| 收尾 | 记录完成决定或说明仍未满足的条件 | 若仍失败，下一次推进须以新的失败证据为依据 |

表中顺序由 Coding 的下一步策略选择。通用 Goal 控制器不固化修复流程。提交完成决定前，产品须重新核对当前代码、要求及证据。

一次测试命令可以正常执行并得到失败结果。工作执行、测试结论和目标完成要分别解释。若复验期间用户增加一个用例，旧报告只能证明原来的范围，新增用例仍需验证。

## 方法和执行器怎样协作

本地 SDK 可显式选择方法，由调用方逐批推进。产品将方法步骤绑定到已有的 Work 执行器。选择模型规划或委派会话时，仍使用相同的工作记录和权限检查。模型建议不能扩大任务、工具范围或验收标准。

## 托管任务的限制

同进程托管场景由 Coding 配置有限预算，分别约束规划调用和执行时限。在仓库任务（`repository`）配置下，可信宿主可显式选择更长的总时限和收尾预留。默认时限为 120 秒，计算器示例（`calculator`）仍以 120 秒为上限。

仓库任务的总时限为 T，可选收尾预留为 R，满足 `0 ≤ R < T`。模型阶段最多使用 `T − R`。默认 R 为零。若总时限为 10 分钟、预留 2 分钟，模型阶段至多占用 8 分钟，收尾仍受原截止时间限制。调用次数、工作项数量和时限各自计量，重试不能重置已用额度。达到上限或无法确定下一步时停止派发，向调用方说明已完成部分、剩余要求和停止原因。

进度接口只读取已有状态。返回 `validity=not_checked` 表示尚未重新核验证据，不能把此结果展示为当前验收通过。同进程契约不承诺服务重启后自动继续派发。

**设计依据**　[预算计算](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/hosted-goal-budget-observation.md) · [最小流程](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [委派](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/delegated-session-execution.md) · [托管执行](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/hosted-goal-loop.md) · [预算](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-020-hosted-goal-budget-and-observation.md) · [收尾预算](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/goal-closeout-budget.md) · [复核反馈](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/goal-review-feedback.md) · [仓库目标](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/hosted-repository-goal.md)

---

[← 多 Agent 协作](19_multiagent.md)　·　[目录](00_index.md)　·　[能力组合与替换 →](21_capability.md)

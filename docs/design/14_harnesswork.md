# 14 HarnessWork 与 Goal

用户提交一项耗时任务，客户端收到受理回执。此时能够确认的是系统已经接下工作。任务是否执行完毕、最终要求是否满足，分别要看 Work 记录和 Goal 的完成决定。

## 单项 Work 的状态

```mermaid
stateDiagram-v2
    accepted --> running
    running --> completed
    running --> failed
    running --> cancelling
    cancelling --> cancelled
    cancelling --> failed
```

等待审批、等待输入和重试可以作为阻塞原因记录。处理器报告发生的业务事实，运行、计划和步骤的生命周期事件统一由 HarnessWork 发布。操作日志以序号 0 开始，后续事件严格递增。

步骤、计划、运行按此顺序结束。运行终态只能提交一次，之后不得追加事件。终态后重试应另建运行，并通过 `retry_of` 关联原运行。

取消请求获准后先进入 `cancelling`。按设计，只有确认执行已结束或已隔离，才能提交 `cancelled`。无法确认时继续等待，或先记下 `reconciliation_required` 再转为失败。Python 基准的部分超时路径仍未完全满足这一要求。

## 调用方如何观察和控制（设计契约）

| 操作 | 保证 |
| --- | --- |
| submit | 返回已受理的信息或工作引用 |
| snapshot / events | 查询快照，或从指定位置之后读取允许查看的事件 |
| wait | 等待结果。超时或断开只结束本次等待 |
| request_cancel | 经授权请求取消，仍需观察最终状态 |

远端可以传递 `WorkRef`，由经过认证的 SDK 客户端构造可操作的 `WorkHandle`。取消请求不保证外部修改可撤销。审批必须携带操作者、策略和审计上下文。

## Goal 如何使用 Work

目标控制器记录当前要求版本、推进批次与工作引用。产品提供下一步策略和领域验收，控制器核对证据归属、当前版本和完成条件。一次修复 Work 已完成时，复验 Work 可能仍在等待，Goal 因此仍需继续推进。

依赖只从可选的 Goal 指向 Work，再由 Work 复用 Harness。基础执行无需感知目标控制。若存在多项工作，按 [目标推进与工作验收](20_goal_execution.md) 中的规则判断何时结束。

**设计依据**　[HarnessWork](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/README.md) · [Goal](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/goal/README.md) · [推进过程](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [工作事实](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)

---

[← Method 工作方法](13_method.md)　·　[目录](00_index.md)　·　[Ontology 本体与语义事实 →](15_ontology.md)

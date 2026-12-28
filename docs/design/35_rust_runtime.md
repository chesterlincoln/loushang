# 35 Rust 执行与资源管理

> Rust 实现建议 · 尚未验证，供工程设计评审。

Rust 中的资源释放应与业务语义一致。最容易出错的情形是用户关闭了一个等待结果的窗口，而服务端命令仍在运行。建议分开设计负责执行的对象与负责观察的对象，避免一次界面操作改变后台任务寿命。

## 资源由谁持有

| 对象 | 应持有的资源 | 何时释放 |
| --- | --- | --- |
| 客户端连接 | 订阅、观察句柄、连接范围的控制权 | 连接关闭或附着失效 |
| 会话运行时 | 输入队列、已绑定能力、会话写入权 | 会话关闭且相关操作完成收尾 |
| 执行管理方 | 运行任务、取消信号和结果提交责任 | 终态与必要的清理结果已记录 |
| 子进程宿主 | 子进程与端点的组合租约 | 确认进程回收并完成端点清理 |

建议由负责状态变更的组件独占写入接口，观察者只持有读取快照或订阅事件所需的能力。异步等待结束后，若连接、授权或资源可能已变更，在产生影响前重新核对。

## 一次取消如何结束

1. 调用方携带目标执行标识发起取消。服务端核对当前控制权，返回请求是否被受理。
2. 执行管理方通知相关任务停止，不再派发后续业务操作，继续执行必要的收尾工作。
3. 子进程宿主等待退出并回收资源。若未能确认退出，保留待清理对象并报告实际状态。
4. 若该操作属于 Work，工作记录组件按 [HarnessWork 与 Goal](14_harnesswork.md) 的条件提交结果。清理错误与原业务结果分别记录，避免用较晚到达的通知改写终态。

## Rust 实现取舍

观察端放弃等待时，只撤销观察关系。为需要异步收尾的对象提供显式关闭操作，允许调用方等待并获得结果。析构用于释放无需等待的本地资源或发出兜底通知，不能单凭析构完成就报告外部进程已经结束。

并发执行多个工具时，按原始调用位置保存结果。即便完成顺序变化，提交给模型的结果也应保持 [Agent 执行循环](09_agent.md) 规定的顺序。

## 哪些标识可以复用

- 受理回执丢失时，按原操作标识查询结果。外部操作结果未知时先核对，避免重复产生影响。
- 同一 Work 内重试时，保留已用预算，分配独立的尝试标识。标识尝试和判断副作用是否重复是两件事，后者按实际操作的幂等规则处理。
- 已有终态后要求重做时，重新受理并分配新的操作与运行标识。通过 `retry_of` 引用原运行。

**设计依据**　[Agent 事件](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/README.md) · [命令生命周期](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-022-command-execution-lifetime.md) · [取消与终态](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/README.md) · [子进程管理](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/atomic-child-session-h4.md) · [资源发布](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/extension-generation-lifecycle-boundary.md)

---

[← Rust 工程结构与依赖](34_rust_workspace.md)　·　[目录](00_index.md)　·　[接口、配置与数据兼容 →](36_rust_compatibility.md)

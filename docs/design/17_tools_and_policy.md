# 17 工具执行、审批与沙箱

模型提出“执行测试命令”时，系统先解析这项操作会访问哪些资源、产生哪些影响。权限判断针对具体操作。用户同意运行一次测试，并不意味着此后所有命令都可以执行。

## 从请求到执行

1. 工具解析参数，按统一格式列出操作对象及可能产生的影响，如修改文件或启动子进程。
2. 策略依据当前身份、工作区和操作范围作出允许、拒绝或要求审批的决定。
3. 需要审批时，向有权决定的人说明目标与影响，记录决定及其适用范围。
4. 执行前重新核对动作、授权和环境。若目标或权限已有变化，不能沿用不匹配的批准。
5. 执行组件在受约束的环境中运行工具，记录实际结果，并为模型和界面生成各自可见的输出。

## 审批和沙箱分别解决什么

| 情况 | 应采取的动作 |
| --- | --- |
| 策略已允许，环境具备所需隔离能力 | 在批准范围内执行，无需重复询问 |
| 操作需要审批但尚无决定 | 暂停该操作，保留请求标识与目标 |
| 已批准的目录发生变化 | 按重新解析的目标核验权限 |
| 必需的隔离条件无法满足 | 拒绝此次执行，说明缺失的条件 |
| 命令已退出但输出被截断 | 保留退出事实，并明确标记输出不完整 |

审批决定可否执行，进程沙箱限制子进程能访问的资源。Python 基准默认关闭进程沙箱。启用后，`required` 要求隔离生效，否则拒绝执行。`best_effort` 在允许降级时须报告告警和实际隔离状态。审批不能取消强制隔离。进程内工具也不能据此宣称受到子进程沙箱保护。

Session 装配沙箱服务，将其执行后端注入 ExecService。工具、产品和子 Agent 共用该接口。这样，新增操作系统支持时只需调整执行后端，各工具仍遵循同样的检查顺序。

拒绝、取消、进程启动失败和进程返回非零退出码应分别报告。取消可能发生在进程启动之后。只有观察到退出结果，才能报告命令的退出码。

**设计依据**　[审批](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/policy-approval-redesign.md) · [沙箱](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/sandbox-runtime-boundary.md) · [工具执行](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/tool-execution-binding-boundary.md) · [Agent 调用](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/agent-invocation-tool-boundary.md) · [输出视图](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/tool-output-projection-core.md)

---

[← 会话与回合执行](16_session.md)　·　[目录](00_index.md)　·　[Workspace 与资源操作 →](18_workspace.md)

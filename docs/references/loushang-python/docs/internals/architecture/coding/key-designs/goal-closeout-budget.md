# Coding 仓库 Goal：有界收尾预算

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/key-designs/goal-closeout-budget.md)

## 问题与选择

采用方案：在已冻结、带摘要的 RepositoryTask 中显式选择 `closeout_budget`；原 Coding profile 将它编译为更小的限制，原 GoalController 记录总额度，原 RepositoryPolicy 同时负责规划输入和准入。没有新运行组件、队列、调度器、用量账本或 Goal/Work 记录 schema。已有私有批次策略仅提取剩余额度投影方法，默认计算不变。

## 私有配置及责任

```json
{"closeout_budget":{"version":1,"work_intents":6,"planning_intents":2}}
```

只接受这三个键，严格整数，拒绝 bool；version=1，总 Work 为 1—6、planning 为 1—2。允许配置小于可完成路径的额度，用于提前停止，而不是自动增加预算。没有该字段的旧任务保留原 20/8 和原验收语义。

该限定模式至多 inspect、repair、verification、review 各一次，check 为零。每次模型调用及 provider 重试上限沿用原规则；Work 数不等于模型调用数，也不是 token 硬限。宿主在一次实施后显式请求原 verify_current 与独立评审；模型不能提供评审决定，也不能将 check 冒充完整验证。输入将 model_actions（inspect/implement/stop）和 work_routes 分开，明确阶段名不能作为模型计划动作照抄。

| 路径 | Work | 规划次数 |
| --- | --- | --- |
| 直接实施 | planning → repair → verification → review | 1 |
| 先读源码再实施 | planning → inspect → planning → repair → verification → review | 2 |

总额度进入原 GoalState.limit 和原 metadata.planning_limits；输入的 limits、remaining 由同一策略及原历史生成。第二条路径检查后，下一次规划看到剩 4 Work / 1 planning、inspect 剩 0。不会一边显示 20/8，一边由宿主偷偷限制为 6/2。

预算编译读取 manifest 的同一份字节，先校验冻结摘要再解析；不以可变的 `task.config` 缓存作为预算权威。Profile 与 Policy 的 limits 是同一函数的派生值，原 Goal limit / metadata 一致性检查继续保留。

## 准入、失败与事实

- 原按 Goal 的 batch intent 计数，不按进程或 epoch 清零，不增加计数日志；未提交和失败的 intent 仍消耗名额。
- 准备 planning 至少保留本次规划、实施、验证、评审的 4 个位置；inspect 至少需要检查及后续四步的 5 个位置，并有下一次规划余额。repair 需 3，verification 需 2，review 需 1。所需后续阶段各自也必须仍有名额；例如 verification 已耗尽时，不再为无法收尾的路线调用模型。
- 这是该单次实施模式的可行路线检查，不是跨进程的资源预留。先检查后仅剩不足额度时，通过原 PolicyStop 暂停，不执行检查或额外模型调用，不重写目标。
- 原受理前两次确认重查额度；只排除与本候选 operation、basis、phase、intent sequence 完全匹配的暂定 intent，避免最后一个合法名额被重复扣减。
- 同 command 重读回执继续沿原幂等路径；不因缓存查询追加 Work。宿主验证/评审先匹配原回执，再在新命令受理前预检同一预算；确定的额度拒绝不写入 pending 命令。prepare 与两次确认仍复核额度。并发、取消、日志追加不明沿原合同。验证失败或评审拒绝不会使 Goal 完成。
- 暂停后恢复按仍可执行的规划路线或宿主验证/评审尾段判断；实施后不再要求额外规划名额。恢复沿用原 epoch 变更，新 epoch 必须重新完整验证；验证名额已耗尽时不允许靠旧证据恢复完成。
- 冷读使用同一个冻结任务，核对 Goal 元数据及各阶段计数。仅有预算不表示目标满足；证据仍须通过原完整验证和独立批准。

## 兼容与比较

默认任务不启用新模式，原 calculator profile 仍为 20 Work；既有调用方不能临时传更大 limit 来覆盖任务上限。新模式通过不同的 planning_limits 元数据显式留下限制。旧 reader 的固定 20/8 校验会将其视为不匹配，不承诺旧版可执行或给出 current；原记录不迁移、不补写。新模式仍是 Product 私有任务合同，不提升为 HarnessWork 通用预算 API。

未选择：另一套 Goal controller、外部第二份预算账本、只靠模型自觉遵守文本，或在失败后自动重开 Goal。是否需要通用配置以及多次实施/复杂重规划，仍是后续独立问题。

# CODING-KD-GOAL-04：低 token 的 Goal 收尾

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/key-designs/goal-low-token-closeout.md)

## 1. 本次 Goal 与成功条件

候选代码必须在新 Goal 中重新完成验证与可信宿主评审，不得使用旧候选的验证记录代替。该路径无需新增模型调用，正常路径只需验证和评审两个 Work。

## 3. 环境与组件协作

```mermaid
flowchart LR
    Host[可信 Coding SDK 调用方] -->|verify_current / submit_review| Product[原仓库 Goal 适配器]
    Product -->|候选 Work / 当前依据| Goal[原 GoalController]
    Goal --> Work[原 HarnessWork]
    Work --> Verify[原完整验证执行器]
    Work --> Review[原评审事实执行器]
    Verify --> Evidence[原 Work 事件与 Session Blob]
    Review --> Evidence
    Product -->|现有验收与冷读| Evidence
```

没有新增运行组件。Product 拥有验证选择和固定任务包；GoalController 仍拥有目标状态与受理；Work 拥有执行及事实；原 verifier 产生验证结果；可信宿主拥有评审决定。模型、子 Session 和 Method 不参与本次收尾执行，已有能力不被移除。

## 4. 最小接口与交互

私有仓库 SDK 增加 `verify_current(goal_id, *, command_id, revision, epoch, expected_inventory)`。调用方先取得当前候选清单，明确授权对此清单执行完整验证。该入口不接任意命令、check 类型、验收规则或模型计划。

1. 复用 owner 的 busy/closed 防护及原输入核查；核对 Goal 当前 revision/epoch、任务摘要和文件清单。暂停、终态、未收敛执行、清理残留或输入不一致均拒绝；不隐式 resume。
2. 构造短命的宿主验证请求，在原 policy.prepare 中只为本次调用提供原 verify_all 候选；仍调用原 controller.advance。请求在 finally 清除，不成为第二条队列或持久状态机。
3. 复用原 verification 候选构造器、Work envelope、report/validation 步骤和 Blob。不得伪造模型 proposal 或把宿主请求记为模型推理。新增候选的 source 显式记录 `host_verification` 版本 1 及完整请求（goal_id、command_id、revision、epoch、expected_inventory）；live/cold 共用核对其与原 batch、basis、inventory 的对应，未知版本拒绝。source.basis 与原 replay 已校验的 batch_intent.data.basis 作 canonical 全字段比较，包含 scope、Session 与 policy 身份，且区分布尔与整数。
4. 先核对持久身份再判断新调用状态：只有同 command_id、同完整请求且有匹配原 host verification intent，才可读取原回执；改参拒绝，原回执尚未形成时保留原未收敛语义，不补发执行。已占用命令 id 却无匹配 intent（含 command_received 后、intent 前中断）明确拒绝重试及改义，保留原事实；不能仅靠核心 advance 的空 data 证明请求相同。普通 advance 与宿主入口互拒命令串用。完成后合法查询原回执仍成立；submit_review 原合同保持。
5. prepare/confirm 继续核对当前依据和 Work 额度。新验证至少要求剩余 2 个 Work 名额，给验证及评审留位置；intent 后二次 confirm 只将匹配自己的暂定 intent 计回准入余额，初始剩 2 可执行并留下 1。不得把其他 intent 计回。这是准入检查，不是跨进程预留。已有当前成功验证等待评审时，新 verify_current 拒绝为 review_required，不重复验证；原普通 advance 同样不能继续规划。若验证失败，本试验立即停止，不调用模型、不提交批准。
6. 完整验证成功后，由可信宿主对同一 inventory、验证 operation/run 和任务摘要进行独立评审。存在实质问题则记录 rejected 并结束；只有无未解决问题时才能 approved。源文件变更导致原评审身份失效，不能完成。
7. 原验收器决定完成；关闭原 owner，再走原冷读。取消、append 不明、进程中断、cleanup 失败沿原语义保留事实和清理凭据；不得自动重发验证或丢弃 owner。

`host_verification` 只是 Product 决策来源标记，不扩展 Goal/Work 核心 schema，也不改变验收证据格式。旧历史不补写；旧默认模型规划入口保持。当前 reader 校验新标记；保留原 policy 版本，因为来源标记不承载新的完成权限，旧 reader 即使忽略此附加标记，仍须按同一完整验证和独立批准事实验收。旧版本不能使用新命令入口；不承诺旧版本理解新来源审计字段或主动续跑。

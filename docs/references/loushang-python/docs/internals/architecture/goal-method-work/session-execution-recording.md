# GMW-KD-SESSION-01：Goal 执行上下文与 Work 来源记录接入

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/goal-method-work/session-execution-recording.md)

## 1. 结果与范围

本地 `CodingGoal` 可以在多批 Work 之间使用同一 Session，并按记录合同将消息引用关联至 Transcript。关闭写入端后，获授权的读取方可以核验来源。委派使用[独立子 Session 的执行合同](delegated-session-execution.md)。

## 3. 三种需求及正交边界

| 场景 | 执行者与上下文 | 复用机制 | 约束 |
| --- | --- | --- | --- |
| 多批 Work 复用原 Session | 当前执行者与连续上下文 | GoalController、WorkRuntime、SessionTurnExecutor | 串行推进 |
| 独立子会话 | 委派执行者与空白上下文 | Multiagent、ForkTier.none | 不继承父历史 |
| 继承父会话背景 | 委派执行者与固定父历史截点 | TranscriptWatermark、ForkTier.all 或 last | 子会话独立写入 |

历史选择、工作区隔离、记录保留是三个不同问题：继承上下文不授予工具权限，也不自动共享/隔离文件；复用现有 agent type 与 workspace lease 决定文件边界。子 Session 的运行历史与父 Session 分离，但现有临时子 Session 不提供跨进程持久历史保证。`all/last` 还受原过滤和模型继承规则约束，不能承诺原始全部消息或不同模型的缓存前缀。

父 Goal 关联父 Work，Product 通过 Multiagent 委派任务并交接证据。子 Agent 沿用 AgentRef 和 incarnation。子 Agent 的完成通知不等于 Work 完成或 Goal 验收通过。

## 4. 系统环境与组件协作

部署范围为同机、同一 Linux 用户和本地 SDK 进程。冷读由独立进程在写入端停止后执行。虚线表示可选委派。

```mermaid
flowchart LR
  Caller["调用方：目标、推进、保留策略"] -->|SDK 调用| P["Coding Goal 接入"]
  P -->|控制与原批次关联| G["HarnessWork Goal"]
  P -->|执行、记录确认及来源交接| W["HarnessWork Work / Session 集成"]
  P -->|显式方法准备| M["Method"]
  P -->|原会话与存储授权| S["Harness Session / Transcript / Blob"]
  P -.->|委派与完成通知| A["Harness Multiagent / Coding 子会话工厂"]
  Reader["独立进程：有原存储权限的读取方"] -->|只读追溯| P
```

| 组件 | 职责 | 不承担 |
| --- | --- | --- |
| Coding Goal Product owner | 持有原 reader、期限与 Work 装配；执行静止后关闭 reader；提供窄的冷读装配 | fork、消息队列、来源格式、摘要、通用投影 |
| Coding 下一工作/验收策略 | 创建标准 executor 时调用共享准备函数；保留规划/验证报告和业务验收 | 新建 Work 引擎、把来源完整判为业务完成 |
| HarnessWork Session 集成 | 抽取现有准备逻辑，供普通 SessionWorkRuntime 与直接 WorkRuntime 装配共同调用 | 识别 Goal、解包任意 Product executor、决定物理路径或保留周期 |
| WorkRuntime / 记录组件 | 按原 v1 记录及返回确认依据 | Session 生命周期、子 agent 调度 |
| Harness Transcript / Blob | 原绑定、消息/父链核验及附件读取 | Goal 要求覆盖、规划路线判断 |

不增加逻辑组件。共享准备函数是 Session 集成内部职责的公开接缝，codec 仍在原记录模块内。依赖保持 Coding → HarnessWork/Harness/Method；Goal core 不 import Coding 或 Multiagent，底层 Harness 不 import HarnessWork。

## 5. 第一切片机制

### 5.1 Product 装配与默认行为

候选接口为 `CodingGoal.open(..., transcript_retained_until: datetime | None = None)`，UTC-aware 截止时间显式提供；None 保持无来源绑定。新装配的 WorkRuntime 使用原 `recording_version=1` 和持久要求，所有实际发布事实仍保留。共享机制有缺省处理，Product 不必为每批 Work 写分类器或合同。

持久要求设置在 Product 的 WorkRuntime recording_policy 上；现有 Goal 候选/dispatch 重建 spec 不透传逐批 recording_policy，本轮不依赖它，也不为接入而改 Goal core 的 spec 合同。

有期限时，Product 从原 Session manager 获取实际 session_file，从同一 SDK 平台装配取得原 store_state_root；创建原 TranscriptSourceReader，再用 WorkTranscriptSource.bind 冻结身份。binding_id 固定由本 Product 命名空间和 session_id 派生，不使用模型输入。reader 一经创建即登记在 owner，后续构造失败也能经原 GoalConstructionError 保留并清理。

任务专属 data_root 的 Session、原 admission 和必要 Blob 必须在承诺截止前保留；关闭 owner 只关闭句柄，不删除文件。不接入普通 Session 自动清理，不默认永久保留。Coding 仅对本候选绑定了来源的模型工作，在准备及原两次 confirm_candidate 中对同一冻结来源调用 source.check：准备时过期返回原 PolicyStop；intent 前确认不通过走原 candidate_outdated 暂停；intent 后确认不通过写原 batch_not_submitted，不 accept。静态 InspectionWork / VerifyCodingCommand 无来源合同，不受这项检查限制；Product 不因全局 source 到期而拒绝它们。更长的新期限只能用于后续 Work，不能修改历史冻结承诺；无期限的新装配不得把旧来源 Work 声称为仍有来源保证。

以上是明确检查点的保证，不承诺时钟与 Work accept 原子化。确认后仍可能在受理/调度期间跨过截止；共享 SessionTurnExecutor 在每轮 before_turn 返回并检查取消之后、调用 prompt 之前再次调用已有 source.check（仅来源已绑定时）。执行前发现过期使本次已受理 Work 失败，不调用该轮模型；已开始 prompt 后到期沿原 report/read 检查失败，不自动延长、不重执行，也不回滚已发生的模型/工具动作。此通用执行前检查属于原 Session 来源职责，不放进 Goal core 或 Product 私有循环；未绑定路径保持原行为。

旧记录和原 Goal 格式不重写；同一日志可有 legacy 和 v1。无来源的新 Work 与旧 Work 都不得因为没有引用而标为来源完整。现有模型规划拒绝 reopen 的限制保持；固定 Method profile 的既有 reopen 按原规则处理。

### 5.2 共享准备接缝

在 `harnesswork.integrations.session` 抽取 `prepare_session_work_source`（候选名称），输入原 operation、spec、原 Session 对象、标准 SessionTurnExecutor 和已绑定 WorkTranscriptSource，返回替换后的 operation/executor。沿用现有检查：精确标准 executor、同一 Session 对象、匹配 session_id、保留键冲突、steps 与 turns 逐项对应、完整 follow-up 数量。调用 source.contract 冻结原 v1 handoffs；不读取文件、受理 Work 或执行 prompt。

`SessionWorkRuntime.accept_operation` 调用同一函数，保留其活动 Work 闸门。Coding Goal 在构造 WorkCandidate **之前** 调用它，再组装 ScopedSessionWork / PlanningWork 等包装，把最终绑定放入原 prepared 表。Goal 写入意图前所见 operation 就包含来源合同；resolver 不临时修改 payload，也不在 accept 之后补合同。包装器必须将原 operation/context 交给内层，不改变实际 prompt/steps。

规划装配有一项必需的表示适配：当前 executor 使用 `turn=turn`，spec 却包含一个 `planning` step，原 _expected_handoffs 会拒绝。本轮将其改为 `turns=(turn,)`，与原单步 spec 对齐，预期组为 `0:0`、step_id 为 `planning`；原 prompt、plan_id、工具/预算包装及响应证明保持。不得通过删掉 planning step 或放宽共享检查来接通。Goal journal 的 batch_intent 仍只保存原批次关联及 Product source，不宣称它持久复制了完整 operation；来源合同持久权威仍是随后原 Work 的受理记录。

不通过鸭子类型追踪 `delegate` 来自动发现执行器；Product 在装配标准 executor 的位置显式调用。无法提前冻结的动态 prompt 不纳入来源保证，若以后需要须另定合同，不能伪装为已覆盖。本轮沿原 profile 的受控输入边界；异步 steer/follow 输入不自动算作冻结清单内独立 prompt，来源交接只证明该清单中捕获并验证的记录。

### 5.3 各类 Work 的记录边界

| Work | 记录确认 | Transcript 交接 | 原业务证据 |
| --- | --- | --- | --- |
| 模型规划 | 原 WorkRecording | 为内部标准 executor 冻结一组 prompt | PlanningWork 的 input_ref、response_proof、proposal/rejection 保留 |
| Method inspect/repair | 原 WorkRecording | 按所有 steps 和 follow-up 冻结多组 | Method 身份、实际执行及后续领域验证保留 |
| 静态 InspectionWork | 原 WorkRecording | 不产生模型 prompt，不附空来源合同 | 原静态检查报告 |
| VerifyCodingCommand | 原 WorkRecording | 不将 execute_bash 伪装成模型消息交接 | 原命令结果、输出 Blob 和验证报告 |

准备、交接或追加失败保持既有 Work 错误路径；原 get_run 是运行观察，新来源查询只消费 get_recording / project_work_recording 的确认依据。此切片增加独立来源追溯，不改变 Goal 领域验收标准，也不把所有 Transcript 材料永久可读增加为隐藏的完成条件。业务 validity 与来源可验证性分别报告。

### 5.4 冷读与资源关闭

沿现有 inspect_goal 的“停止 writer 后只读”使用前提增加异步来源读取入口 `read_goal_work_sources`，不改其同步业务验收接口。调用方提供原 data_root、session_id、goal_id，并持有/注入原 TranscriptSourceReader。reader 使用调用方可信 Product 配置中的实际 session_file、conversation_id 和原 store_state_root；文件名来自原 Session manager / 现有布局读取，不从 Work 日志中的路径选库，不新写 binding.json 或来源索引。函数核对 Goal/Work 关联及配置的会话，再由共享 reader 验证实际库、header、固定记录及父链；不搜索其他库兜底。

对每批复用 project_work_recording → project_work_transcript → resolve_work_transcript。以原冻结 binding_id/期限重建 reader 绑定并比较实际 store identity；Work 合同不能授予读取权限。不产生来源合同的批次统一报告 `not_declared`，由原 phase 说明其是否为静态检查/命令验证；不能把未知 phase 或少合同标成“完整”。已有合同缺组返回原 missing_handoffs；格式、身份、期限、来源读取错误均明确失败，不能吞掉后返回完整。

`not_declared` 只用于已成功读取并核实关联的有效 Work：找不到原 Work、关联冲突、日志损坏必须报告 unresolved/错误，不能降级成未声明。原 batch_not_submitted 单独表示未提交，并核对没有相矛盾的 Work；不制造缺省 run。复用现有 inspect_goal 的关联规则，若需共享则抽取 Product 私有纯核对函数供两入口调用，不维护第二份批次状态或映射。

首版来源读取返回原共享投影/解析对象及批次关联，不另发持久视图格式。每个有合同的 Work 分别按其原冻结期限构造 WorkTranscriptSource（复用同一个注入 reader），不得将最新 Work 的期限套到所有历史。bind 只核库身份，实际 resolve 必须 read 后才能声称记录可验证。每个 Work 的解析沿原实现批量读同一来源；多 Work 仍可能多次读完整文件，本轮不声称一次全 Goal 扫描或消除写放大，不为此新建缓存/索引。

关闭顺序：原 begin_close → 查询/策略回调静止 → Work executor 与交接 settled → 关闭来源 reader → 关闭原 SDK/Session → retire Goal → 原 Goal writer 最后关闭。reader 关闭失败保留 owner、依赖及清理凭据，后续 close 重试；不提前释放 Session。

冷读函数只借用调用方持有的 reader，不创建隐藏 reader，也不取得其关闭权。调用方在读取成功、失败或取消后统一 await reader.aclose；若清理失败，继续保留该 reader 及所需资源，后续对同一对象重试。读取错误与清理错误均须保留，清理异常不得伪装为读取成功；复现脚本不得只依赖函数局部临时对象或吞掉 finally 错误。函数本身关闭自己打开的原 Goal 只读 owner；不能将这个 owner 与借用 reader 混为同一寿命。取消仍由共享 settled I/O 收敛，无第二套取消驱动或固定等待时间。

实现补充：若函数自有 GoalJournal 关闭失败，`GoalWorkSourceCleanupError` 携带原 `owner`、`read_error` 和 `cleanup_error`。调用方保留该异常，对同一个 `owner.close()` 重试后再重开日志；读取成功时 `read_error` 为 None，读取失败或取消时保留原异常。借用 reader 的关闭责任仍属于调用方，不因该异常转移。

```mermaid
sequenceDiagram
  participant P as Coding 装配/策略
  participant B as 共享 Session 来源准备
  participant G as GoalController
  participant W as 原 WorkRuntime
  participant S as 原 SessionTurnExecutor/Transcript
  P->>B: operation + spec + 标准 executor + 已绑定来源
  B-->>P: 冻结合同的 operation + 来源 executor
  P->>P: 安装原权限/规划包装
  P-->>G: 原 WorkCandidate
  G->>G: 原 batch intent 与 dispatch 前确认
  G->>W: accept 原候选
  W->>S: 执行原 prompt
  S->>S: 提交消息、读取原来源、核验身份与父链
  S->>W: 原引用 / 交接完成事实
  W-->>G: 原执行结果
  Note over P,S: 关闭所有执行 owner 后，新进程按原授权只读；不重发 prompt
```

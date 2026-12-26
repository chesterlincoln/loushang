# HIN01 · 工作进行中追加的输入去了哪里

[受理与撤回提案](../../proposals/harness-queue.md) · [评审](../../reviews/harness/queue.md) · [任务差距](../system/practice.md) · [续接约定](../../design/03-continuation.md)

用户在整理借阅明细时先要求“再做一份月报”，随后补充“按分馆统计”。用户可能错过确认，换端后只想撤回月报。宿主需要回答哪一条已排队、属于谁和哪次任务、原文是什么、撤回是否生效。输入尚在排队时，不能据此清除另一端的草稿，也不能声称模型已经处理。

## 依据与限度

按指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 核对。以下路径相对上游 `docs/internals/architecture/`。仅查阅设计及其公开协议，未查 Python 源码、测试、示例或已放弃的 Rust 版。

| 原文 | 已有职责 | 对本节点的约束 |
| --- | --- | --- |
| `harness/host-turn-session-orchestration-core.md` 22–30、`harness/application-input-runtime-boundary.md` 5–46 | Harness 编排预检、排队和消息构建，维护快照、通知、消费和清理。直提消息与入队路径不同，应用消息身份与日志位置分开 | 不新增第二条会话消息写入路径。直提去重无法证明排队任务只执行一次。受理持久化为 Rust 续接要求 |
| `harness/session-rpc-operations-boundary.md` 14、`harness/session-rpc-operation-boundary.md` 76–85、`harness/session-runtime-events-boundary.md` 34–42 | 可查看和清理待发项。中止、清队列、停止命令各有入口。事件只作观察 | 针对一项追加撤回凭据，保留原记录。上游整队清理和提示更新另验 |
| `agent/README.md` 128–160、`harness/multiagent/agent-input-facade-boundary.md` 32–50、`decisions/accepted/ARD-022-command-execution-lifetime.md` 76–86 | 补充优先于后续，系统终态通过单独邮箱交付，不进用户预览。等待响应和邮箱竞争同一终态 | 只允许两类用户输入。安全点由 Agent 决定，命令终态由执行方和宿主核实 |
| `gui-session-capabilities.md` 6、`appserver/detachable-local-workspace-g16.md` 964–971 | 用户能看当前会话文本、返回原草稿。确认只清同成员和同修订，失败或未知不重发 | 草稿和已发送历史归不同来源。待发用户文本不可伪装成已发送的历史。回看条数和附件交互另议 |
| `apphost/durable-hosted-application-continuity-g13.md` 77、`hosted-session-commands.md` 51 | 托管命令区分补充、后续和中止。上游未保证队列、批准或在途任务跨崩溃存活 | Rust 复验本地排队记录可恢复，保留实际执行未知和重授权限制，不承诺互读 |

## 与 Rust 现有能力逐项比较

[产品清单](../../PRODUCT.md) P02、P03、P07、P08 及[覆盖清单](../../reviews/coverage.md) P03.1 要求宿主把连续交互与恢复连起来。固定起点 `4c08a6332` 和本次副本 `4922c8c01` 的 `src/harness/{mod,session,runtime}.rs` 均用 Begin 启动输入，Session 内部的队列只管理工具调用。副本实测，运行中再 Begin 被 State 拒绝，重开查不到这条补充。不能把补充塞进审批备注、工具结果或另一次模型调用。

- [AG02](../../design/agent/03-inputs.md) 与 [AG05](../../design/agent/06-wait.md) 已规定取件和等待顺序。Host 返回已接收意味着下次准备上下文时能读到已提交输入。现有 Harness 驱动未给活动用户输入提供此种提交。原型只补接收侧，不能用排队回执满足 Host 的这个返回条件。
- [H06](../../design/harness/09-resume.md) 在 `ab3d79911` 检查选中的会话历史并独占接管。准备后仍可有写者；只改变用户队列时，会话摘要没有变化。接管须再读受理凭据，保留 [H02](../../design/harness/05-writer.md) 的单写者与[结清](../../design/harness/06-settlement.md)规则。旧批准、清理职责和输入不得随接管重新授予。

| R2 差距与所有者 | 本节点的可观察判据 | 仍须完成 |
| --- | --- | --- |
| HIN01.A · P03.1、J02/J24 | 两类文字按受理顺序可查，原始内容不改，系统来源不可编辑。指定单条撤回，其他条目不变 | P03/P08 真实历史取回、草稿修订、附件和操作反馈 |
| HIN01.B · P03.1、J23 | 重发同一请求只得原位置，异参冲突。丢确认后查身份、原叶和原文。证据缺失、版本倒退时停用 | P07/P08 跨端查询、可信校验点保存、事件缺口恢复、真实撤权 |
| HIN01.C · P03.1、J22 | 当前写者仍在时不能接管。旧代视图不能新增记录。接管后保留旧项，隔离新任务与未决执行 | P03/P07 在途交接、分支、导出和清理，既有会话准入与容量演进 |
| HIN01.D · P02.1/P03.1、J24 | 受理或撤回不推进会话、发放许可或声称送达 | 后续独立节点验证交付认领与会话提交的一致性、撤回竞争、上下文、整队清理和事件。再联调 AG05 唤醒、邮箱、真实命令、取消与结清 |

以上均不替代[真实任务](../../acceptance/product.md)或 P03.1 整体验收。

## HIN01.E · 目录满额后是否还能接管

这是 P03.1 与 J22、J23 的跨节点缺口。上游 `apphost/durable-hosted-application-continuity-g13.md` 第 77 行把会话恢复交给产品和 Harness。4096 项是 Rust [目录发现](../../design/harness/07-discovery.md)的本地约束。Rust `0ab05fbf6` 包含 [H08 独占创建](../../design/harness/10-creation.md)，会话需两个新名字，队列另需一个。旧原型只检验队列内的数量和字节数，遗漏了同来源的总项数。实测 4094 项时 H08 创建成功，原队列实现又增加一项，此后重新扫描返回 Capacity，整个来源都不能走 H06。

已核对的其他约束不变。补充判据为首次启用须与同来源的受控创建者串行核实余量。满额不建、不删且原写者可继续。余一项可建队列。更新已有项不永久增加名称，正常写完后能接管并核实原请求。并发争用须拒绝超额，不得占用另一个会话的身份。

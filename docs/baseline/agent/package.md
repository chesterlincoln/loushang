# AG04 · Agent 串行循环的独立使用与交接

[产品范围 P02](../../PRODUCT.md) · [S03](../system/upstream-scopes.md) · [J24、J26](../system/practice.md) · [外部契约](../../proposals/agent-package.md) · [使用与实现](../../design/agent/05-package.md) · [评审](../../reviews/agent/package.md)

在 lane/gui 工作树核对 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。以下路径相对 docs/internals/architecture。依据公开设计和接口约定，未推断 Python 运行结果。产品要求复杂工作可治理、可核验。按 architecture-overview、subsystem、agent/ARD-001 与 decisions/ARD-001，宿主为不同角色准备运行，Agent 独占模型和工具循环并通过端口注入行为，AI 完成一次模型调用。观察状态、会话消息和工作履约各有依据。

## 从旧对象到当前消费者

Rust 起点 `4c08a6332`，设计快照 `224662b23`，实现验证基准 `20d90ce05`。两版之间 Agent 与 AI 的运行库、依赖及既有测试未变。核对 [Agent01 记录](../../reviews/agent/01-loop.md)中的送审清单及当前[正式设计](../../design/agent/README.md)。各行所列 Rust 源文件相对 src/agent，测试和示例省略 .rs。

| 送审对象 | 重新核对的行为和变化 | 复验证据与未完成项 |
| --- | --- | --- |
| Agent01-D 的 agent-loop 提案、prototype、mod、examples/agent、tests/agent | 临时原型与提案已由 01-loop 及公开 Host、Sample、Limits、Control、Failure、Exit、Report 和 run 接替。起点即有 drive 和十项测试 | 同一消费者必须能从公开入口提交回复、拒绝工具、续接，失去提交或预算时停下。不能以历史原型代替复跑 |
| Agent01-I 的 mod、drive、示例与契约测试，I2 的 AI 装配及 I3 的恢复反例 | I 当时有 HTTP 500，保留为失败记录。AI 在返回 Reply 前核验整批签名，Agent 在提交前核算重复和额度，Host 再核对完整会话 | tests/agent 的未知第二工具、重复、截断、拒绝后新 ID，AG04 再验裁剪掉旧记录后由 Host 拦截 ID 冲突。历史临时日志不作当前证明 |
| [AG01](r2-loop.md) · 1b12c77e5 · 02-cancellation、mod、drive | 起点用运行信号覆盖单次请求信号。现保留两个作用域，等待在途操作收尾。准备回调仍须自行持有唤醒途径 | tests/agent、agent_cancel、agent_boundaries，examples/agent、agent_cancel。AG04 复核等待准备时由宿主协作取消。非协作等待无退出时限保证 |
| [AG02](inputs.md) · 9f7224d65 · 03-inputs、mod、drive | 起点助手文本即结束。现有 InputKind、Host::accept_input、continue_after_reply。核对 Mailbox、Steering、FollowUp 的交付点及跨输入余量 | tests/agent_inputs、examples/agent_inputs。AG04 在第二项工具等待时加入逆序标识的补充与后续，按提交顺序采样，逐轮核对角色专属输入和整份历史。持久去重仍归 P03 |
| [AG03](observation.md) · e66eb056b · 04-observation、mod、drive、monitor | 起点只给 Host 显示增量。现有 observe、EntryPoint、Progress、Phase、RunMonitor。复核拦截、明确返回、丢弃驱动和观察者断开 | tests/agent_monitor 和上述四个测试目标，examples/agent 的 --observe。AG04 核对双角色正常开始与续接的完整通知、宿主提交日志及第二项未决的观察顺序 |
| AG04 · scripts/check-ai.sh、Cargo.toml、Cargo.lock、src/lib.rs | 旧独立工程只能靠评审临时材料还原。应用依赖和共享 feature 可能掩盖向上引用。单个角色的内存用例未串起不同权限、输入与额度 | 共用 AI26 的裁剪及核锁方式。新增 tests/agent_roles、examples/agent_roles。用只导出 agent 和 ai 的工程及完整依赖工程复验，不宣称已独立发布 |

## 与上游逐项对照

| 依据 | Rust 取舍、用户影响和后续判据 |
| --- | --- |
| agent/README.md 29–64、95–152、181–197 的有状态门面、启动、清空、报错与代理流 | 可变 Host 持有会话、模型、工具与队列。一次借用驱动一次运行。准备时提供 AI 快照，退出和失败走 Report。无共享可变消息列表、隐式 reset 或自动写入错误消息。不同角色新建宿主，恢复前核实记录。可注入 Adapter，未承诺 Python 代理协议、配置或历史格式互通 |
| 同文 128–159 与 harness/application-input-runtime-boundary.md | Rust 由宿主选择单条或批量提交。完整答复后空队列以零轮 Complete 返回。P03 验证输入身份、重复投递、重启和每条答复配对，P07/P08 验证丢回执后只查询。当前 src/harness/runtime.rs 的 history 只取四组问答摘要，同一 Begin 中多次文本可能仅保留末条 |
| 同文 66–94 的注册顺序、去重、取消信号与空闲等待 | AG03 选择可克隆的独立只读游标。调用者等待驱动返回，慢读者可漏读，丢失观察者不会传播取消。无按注册顺序等待监听器的保证。需要授权、阻断或提交时走 Host。P07/P08 必须另验权限过滤、断开重订和从权威来源补查 |
| 同文 161–180、decisions/ARD-001 第 2 节的调度与工具钩子 | 上游允许预检后并行执行、源序给出结果，单项串行覆盖全批。Rust 按 [01-system](../../design/01-system.md) 同会话逐项等待，Host 在执行前后治理。AG04 分别验证不可见签名整批拦截、首项成功后撤权、第二项效果未决。撤权反例在内存里改变执行许可，分开核对交付次数、动作和已提交结果。牺牲无冲突读的吞吐，避免未建模的资源和撤权竞争。独立会话并发不能证明批内并发。P02.1-parallel 保留为差异复核，若要改变公开顺序，先证明冲突隔离、撤权、源序提交及未决核实，按规则确认后再设计 |
| 同文 166–179、198–202 与 decisions/accepted/ARD-022 第 48–86 行 | ToolDispatched 和 ToolReturned 仅表示端口边界。内部进度、单命令停止和清理由 P03、Hosting 提供。**P02.1-wait 待独立研发**。长命令让出等待、补充唤醒、整批配对、等待与邮箱争用同一终态、拟结束前结清仍需 Agent 与 P03 协作验证，进度不能引发轮询。当前无此结清协议。J24 仍开放 |
| harness/multiagent/child-session-composition.md 的创建、驱动与清理 | AG04 只验证两个受信内存宿主调用同一运行器，角色没有自授权途径。P03/P04/P05/P06 在 J26 验证受控子会话、角色能力、来源截点、父许可不可借用、撤权及清理失败保留容量。P01.3、P03、P07 还须复核同名换址的授权，不能只比较模型 ID |

与两版共用的判据是可恢复的提交顺序、单一执行权和最小可见范围。具体监听 API、错误对象和工具调度并无二进制或传输兼容承诺。只验证 AG04 不能关闭上述差异和联调义务。

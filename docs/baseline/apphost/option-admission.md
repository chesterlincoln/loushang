# AP01 · 受信宿主复用 AI 选项时会发生什么

[装配提案](../../proposals/app-option-admission.md) · [应用契约](../../design/apphost/01-service.md) · [配对问题 HA02-R1](../../proposals/pairing-policy.md) · 应用整改（本地资料 `docs/remediation/06-apphost.md`）

## AB1 · 任务和依据

受信嵌入者把一次独立整理历史时的选项带到有工具的会话。用户希望在提交前获知配置不适用，保留草稿、目标和操作号。更正时还要分清上次是未提交、已提交还是结果不明。涉及 P07.1 装配与 P07.2 失联核对，范围仅为直接装配的一条错误路径。

在指定工作树核对 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。仅查 `docs/internals/architecture/` 下的公开设计。早期参考摘编只用于定位职责。

- `subsystem.md` 147–149、169–172 与 `apphost/README.md` 44–59 把规范绑定及释放交给宿主。Python 的宿主核心不依赖 Harness。Rust 当前 App 同时有嵌入装配与交互服务职责，本节点只在消费 Turn 的装配入口检查，不能据此让通用路由理解会话内部状态。
- `decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md` 8–10、21–32、53–66、80–88 把准备、受理、已提交和尝试分开。失联后须在读权下按原身份核对。该文标明实现未开始，所述当前行为只作上游文档证据。未找到对 Rust 的 Pairing 配置、错误优先级或布尔返回值的约定，不推定跨语言兼容。
- Rust [治理](../../design/harness/02-governance.md)要求本轮工具完整配对。[AI 的工具规则](../../design/ai/12-tools.md)允许独立 SDK 显式丢弃未配对项。宿主必须暴露这项冲突，不能默许一种请求而执行另一种。HA02 是待审提案，本节点不假定该修改存在。

## AB2 · 两条可区分的反例

Rust 基准为 `1ea8fcbeedc01813feb72a44d4d81d6a544acf68`。文件位置均相对该版本。

1. `src/apphost/service.rs` 118–164 只校验模型标识和状态。295–328 在调度前记下操作号并返回布尔受理。`src/harness/runtime.rs` 80–118 先提交 Begin，232–245 构造实际选项时由默认值补齐配对策略。即使独立调用方指定 DropUnpaired，仍可能生成真实会话记录并调用适配器。不能从中推断有工具结果被删或发生网络发送。
2. 只在隔离副本中模拟下层于 Begin 前返回 Policy。`src/apphost/service.rs` 240–293 对外层错误一律报记录不可用，304–313 先查内存再看状态。同号同文可能只查到缓存，换文可能冲突，持久来源却查不到该操作。该组合用于检验故障传播，不能归为原版下层的行为。

两条路径都用公开 App、Client、Session 和受信离线适配器观察。比较返回、状态、准备与调用次数、重开后实际记录。第三组只改变宿主装配，保持基准下层，复查旧受理与原号更正。真实托管、授权换代、跨进程丢回执及仍在执行的工作由 APP-01 至 APP-03 联调，均未放行。

## AB3 · 独立调用结果

AP01-D1 归档的 `original-1.log` 与 `blocked-1.log` 分别保留上述两条反例。Tokio 单线程中在让出执行权前，二者均得到 Ok(true)、Running 和游标 0。原版最终回到 Idle 并留下 3 条记录，准备、固定记录器和离线发送各 1 次。仅探针进入 Fault、提示记录不可用，三者及记录条数均为 0。两组同号同文重发均为 Ok(false)，换文均冲突。这证明单看布尔值无法分辨已持久提交和内存占用。候选观察及界限见[装配提案](../../proposals/app-option-admission.md)。

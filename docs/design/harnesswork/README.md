# HarnessWork · 查看一次工作实际登记了什么

[内部设计](01-ledger.md) · [公开契约](../../proposals/work-ledger.md) · [上游与缺口](../../baseline/harnesswork/ledger.md) · [评审记录](../../reviews/harnesswork/ledger.md)

`loushang::harnesswork` 的 HW01 覆盖单进程内的工作受理、已确认来源的交接与只读回放。适合在多个会话参与同一工作时核对最初受理的版本，以及每条来源在该工作中的位置。它只依赖标准库。使用者是已核实权限与来源的受信宿主。不要把这些 API 直接交给客户端、模型或插件。

## 运行示例

在工程根目录运行，不需要模型或会话凭证。

```sh
cargo run -p loushang --example work_ledger
cargo run -p loushang --example work_cut
```

[跨会话分析](../../../examples/work_ledger.rs)以产品身份调用 [Method](../method/README.md)，冻结候选和已选请求，按候选顺序投影阶段。两处合成来源的提交号都是 1。账本按工作先后记为 1 和 2。示例释放写者后从保留的副本读出原批次、版本、步骤与两个会话的不同来源。

[丢失回执](../../../examples/work_cut.rs)演示取回原操作时历史已经推进。旧副本缺少最后一次交接，重建会报 History。取到完整历史后，按独立取得的回执取前缀，可以分别查看截至序号 1 和 2 的状态。

## 写入与读取

1. 每个产品和工作区由唯一所有者持有 `Ledger::new(scope)?`。使用稳定实例标识，不能把重名工作区当作同一 scope。宿主为每次履约分配全新的 WorkId。另建账本无法接管原工作。
2. 在产品层保留完整不可变候选和领域输入。构造 Admission，明确目标与要求修订、批次、方法与修订、binding、步骤和角色、可交接的原库与会话分支。调用 `ledger.accept(admission)?` 得到受理回执，工作内序号为 0。会话名单随受理冻结，若换端后需要另一会话，须预先确认并登记其来源分支。
3. 先在原提供者处确认提交位置、版本、步骤与工作归属，再调用 `ledger.link(&head, link)?` 取得下一回执。每条交接都用独立操作号。head 是该工作预期末尾。不同会话或分支的位置各自递增。账本不允许同一来源位置换版本或转作另一工作。
4. 回执丢失时核对当前权限，再用 `ledger.find(operation)` 查询。完全相同的命令可以按原参数和原前驱重取原回执。未命中时先核实原持有者，不能据此重发外部操作。核权失败或旧写者已失效时禁止直接提交。
5. 用 `ledger.history(&work)?` 取全部记录。需要在写者继续推进或释放后查看时，先复制该切片，并另行保管已确认回执。调用 `View::replay(&cut, entries)?` 要求输入恰好覆盖序号 0 至 cut。通过 admission() 核对原始描述，head() 核对截点，latest(step) 查看该步骤截至当时最后登记的 Link。需要追溯全部来源时遍历 Entry。相同分支祖先可出现在不同视图，不能据此重复计作独立证据。

## 错误和边界

| 错误 | 处理 |
| --- | --- |
| Invalid、Scope、UnknownWork | 核对标识格式、声明重复、实例与工作身份 |
| Conflict | 对照原操作的全部字段、批次、来源位置和原预期回执，不能改写原记录 |
| Foreign、UnknownStep | 核对原账本、工作与受理时的来源和步骤名单 |
| Stale | 先查工作最新历史和分支内位置，不覆盖并发写入 |
| History | 检查副本是否缺项、混接或超出指定截点。不能从可见尾部猜测本应有的截点 |
| Capacity | 保留历史及原回执，不能靠新建同名账本或删除旧记录继续写入 |

标识为 1–128 个 ASCII 字节，首字符字母或数字，后续可加点、短横线、下划线。两个修订和来源提交号均为正 u64。步骤和来源各 1–128 项。单账本最多 256 份工作、合计 16384 次交接。工作与交接容量分开，已确认操作的重试不消耗额度。

原始记录含内部标识，不能直接外发或写日志。工作层不查库、不读取原文。产品需重新核实 binding 的内容、原库实例、分支祖先与记录版本，确认授权和检查主体。查看历史不代表仍能读取原记录或已经完成工作。进程退出后无法从这些内存对象恢复，本节点未提供持久后端、调度、终局、审批或交付判断。

## Goal 与首批工作

[目标准备与受理](02-goal.md) · [评审](../../reviews/goal/planning.md) · [批次示例](../../../examples/goal_batch.rs) · [修订示例](../../../examples/goal_revision.rs)

受理回执的序号为 0。若原账本后来记录了来源引用，要核对首批受理时的内容，使用 `View::replay(&receipt, &history[..1])`。先通过 `history.get(..1)` 确认存在，历史缺失则报告无法核实。要查看最新进展，另取权威最新回执和对应完整历史。两者不能混用。

同一目标允许 128 次变更。若每次都重新准备最大任务集，仅历史任务文本即可达 128 MiB，另有元数据和结构开销。当前适合可信本地宿主。多用户宿主须对目标数和总内存另行限额，不能将单项上限当成整个服务的内存预算。

## 尝试与独立检查

[使用说明](03-attempts.md) · [评审](../../reviews/harnesswork/attempts.md) · [复验和版本变化](../../../examples/work_review.rs) · [等待原始证据](../../../examples/work_pending.rs)

HW02 记录一次尝试的意图、来源、结果与独立检查。历史通过仅对当时的产物版本成立。产品引入可变版本标识前应在发布前按账本规则验证，不能等到结果交接后才发现标识无效。

- [单工作派发与终局](04-lifecycle.md) · [评审](../../reviews/harnesswork/lifecycle.md) · [示例](../../../examples/work_lifecycle.rs) · [测试](../../../tests/work_lifecycle.rs)

- [多批目标与隔离恢复](05-series.md) · [评审](../../reviews/goal/series.md) · [连续两批](../../../examples/goal_series.rs) · [显式激活](../../../examples/goal_activate.rs) · [契约测试](../../../tests/goal_series.rs)

- [单工作只读重建](06-rebuild.md) · [评审](../../reviews/harnesswork/rebuild.md) · [示例](../../../examples/work_reopen.rs) · [测试](../../../tests/work_rebuild.rs)

- [单工作保管与确认](07-custody.md) · [评审](../../reviews/harnesswork/custody.md) · [中断核实](../../../examples/work_disconnect.rs) · [测试](../../../tests/work_custody.rs)

- [重启续写一项工作](08-resume.md) · [评审](../../reviews/harnesswork/resume.md) · [续写](../../../examples/work_resume.rs) · [封账](../../../examples/work_resume_close.rs)

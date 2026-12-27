# 生成脱敏活动记录

[依据与差距](../../baseline/harness/export.md) · [公开契约](../../proposals/session-export.md) · [评审](../../reviews/harness/export.md) · [可运行示例](../../../examples/session_export.rs)

用 `cargo run --example session_export` 预览当前脱敏范围。示例在临时目录模拟中断，真实导出只需读取已获准的 [SessionSnapshot](../harness/03-inspection.md)。不要为导出而中断活跃写者。应用层核实原用户、工作区与分享对象后，使用 `loushang::production::transcript::export(&snapshot, Format::Html)` 获取独立静态网页，或使用 `Format::JsonLines` 得到逐行 JSON 字符串。文件创建、授权和传输由装配方负责。

**分享前必须核实接收方可以知道活动次数、先后、审批关系和结果。** 记录中没有原身份、标题、消息、工具参数、文件内容、调用标识、时间、版本文本、备注或资源。也不提供原文摘要。只含已读版本的动作。它可能已经过期，不证明外部效果、存储已同步或工作已交付。先让操作者检查生成内容，发布时重新核对版本与权限。不能将记录用于恢复、批准或重新执行。

## JSONL v1

每行一个 UTF-8 对象，以 LF 结尾。首行 format 为 loushang.activity.v1，authoritative 为 false。revision 是可见记录数，state 为 idle、running、pending、executing 或 unresolved。legacy_resolution 为 true 时历史含人工解除，只能查看。omitted 列出 identities、titles、messages、tool_details、notes、times、resources。空历史仅含首行。

其后每行含 sequence 与 event，按 1 到 revision 连续排列。只有下表指定的事件带 reference，值为严格在前的序号。读者须核实格式、行数、事件和引用类型，未知版本或不兼容内容停止解释。没有身份、跨档案引用或认证机制。不要依赖属性顺序。

| event | 含义 | reference |
| --- | --- | --- |
| rename、input | 更改标题、用户输入 | 无 |
| reply、tools | 模型纯文本回复、带工具请求的回复 | 无 |
| observation_ok、observation_failed | 观测成功、失败 | 无 |
| proposal | 提交操作申请 | 无 |
| approved、refused | 批准、拒绝 | proposal |
| result_ok、result_failed | 执行返回成功、失败 | 无 |
| turn_completed、turn_unsuccessful | 回合完成、未成功 | 无 |
| interrupted、note | 中断、用户备注 | 无 |
| legacy_resolution | 旧版人工解除，不能充当执行方证明 | 无 |
| confirmed_not_started、confirmed_success、confirmed_failure、confirmed_cancelled | 原执行方确认未启动、成功、失败、已取消 | approved |

## 含本地收录的 JSONL v2

主历史含 [本地收录](../harness/11-queue.md) 时，首行 format 改为 `loushang.activity.v2`。其余字段和事件沿用 v1，新增行只有 sequence 和 event，事件名为 `input_committed`。它与开始回合的 input 不同。HTML 在原序号说明本地会话已收录、模型接收情况未知。仅排队或撤回不产生主历史行，无收录时保持 v1 输出。

不写出正文、请求 ID 或渠道字段，顺序仍可能提示渠道。例如工具结果后立即收录的只能是 Steering。接收方无权知道这类信息时禁止分享。使用 [字节与兼容性测试](../../../tests/input_activity.rs) 核对新旧版本、工具边界和分享范围。输出顺序由导出器固定，读取方仍按键名解析。

## 输出边界

两种格式使用相同的阶段和动作映射，只允许固定词表、布尔值和经过重演的序号。HTML 使用原生有序列表，引用带井号，禁用外部资源。每次追加前按 UTF-8 字节计数，包含头尾与换行。上限 4 MiB，超出返回 Capacity，不提供半份。Encoding 表示无法转为活动记录，不能退回原始序列化。输出上限不包含输入快照或分配器余量。转换同步完成，不占用写锁。

运行 `cargo test --test session_export` 和 `cargo test --lib production::transcript` 验证两种格式、保密字段替换、阶段、审批引用、记录上限与写入并行。P07 和 P08 仍需验证脱敏预览、文件发布与端间传输。

## R23　确认后保存活动副本

[设计与限制](../../proposals/r23.md) · [保存示例](../../../scripts/tool-consumer/examples/save.rs) · [六项契约](../../../scripts/tool-consumer/tests/copy.rs) · [实测入口](../../../scripts/check-activity.sh)

原有 export 仍只编码。受信宿主要在本地保存核对过的副本，可以改用同模块的 prepare。Linux x86_64 下在仓库根运行 `sh scripts/check-activity.sh`，需要离线锁定依赖、rustfmt、Clippy、GNU diff 和 /dev/full。示例采用单一合成用户与临时私有目录，核对 5 条记录后显示执行结果未知。退出即清理。不要把它的模拟授权当作真实身份核验。

1. 使用受信登记分配一个操作、来源和接收者，打开与工作区、会话存储分离的本用户独占 0700 目录。使用本地可信文件系统与 procfs。宿主实现 Disclosure，按 purpose 核对原登记、当前身份、实际目录、格式、版本、代次和披露范围。每个操作只确认一份预览，重新授权必须换代。禁止插件或客户端指定任意文件名和字节。
2. 在工作线程调用 `let draft = prepare(&view, Format::JsonLines, &folder, &host)?;`。复核权限后让操作者查看 draft.text()、接收者、draft.name()、draft.revision() 和省略范围。取消直接丢弃。确认后串行核对原来源、权限与全部写者，重新取快照并执行 `draft.publish(&current)?;`。宿主保管同一意图与状态，不能只比可见条数。任何结果对外呈现前再核权。
3. 拒绝或取消为 Denied，历史变化为 Stale，编码错误为 Render。Unavailable 包括检查点计算失败、目标不支持或发布前暂存失败。Occupied 表示同名项已经存在，不覆盖也不推定成功。Unknown 表示发布结果或目录同步无法确认。保留原操作、目的地和完整独立证明，在重新获准后核实。不得自动重试、删除已有文件或根据同名同文宣称完成。

保存使用未命名的 0600 文件，同步后链接为 activity.html 或 activity.jsonl，再同步目录。若中途失权，发布前最后检查可以阻止链接，已经进入发布区间的效果不能承诺撤销。仅表示本地文件可核，接收者是否已取得副本另计。U07、U28 与 J19 仍须验收实际登记、恢复、交付与四端。

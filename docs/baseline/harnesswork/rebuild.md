# HW04 · 工作历史的只读重开

[提案](../../proposals/work-rebuild.md) · [评审](../../reviews/harnesswork/rebuild.md) · [P05](../../PRODUCT.md) · [J23、J28–35](../system/practice.md)

用户在异地核对库存报表，工作区主机在独立检查中途退出。重开时要知道当时已交出哪次操作、此前哪些失败已有原始记录，不能因界面无进度而再发一次。若已登记通过，原文件可能已换版，旧结论仍须可追溯。首个可验收目标是同一可信环境下，冷读一项工作的指定权威截点并独立核实原报告。暂不恢复执行者或整组目标的控制状态。

## 现行依据

核对 zhnt/loushang 指定工作树 lane/gui `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。下面路径相对上游 `docs/internals/architecture/`。仅读架构、设计和已交付行为说明，未看上游测试、示例或实现，未运行 Python。

| 依据 | 已确认事项、已知差距与取舍 |
| --- | --- |
| `architecture-overview.md`、`subsystem.md`、`harnesswork/README.md` | Method 指定合同，工作层持有受理、生命周期、证据引用与重放。Session 原文、运行事件与本体投影各有来源。Rust 不给客户端第二本业务账，也不复制消息和工具正文。 |
| `decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md`、`harnesswork/key-designs/fact-retention-replay.md` §§2–3、6、11 | 已接受，分段实现。原实现区分活体观察、追加确认与受控冷读。权威记录须保留身份、生命周期、结果和必要关联。来源不足、正常失败和未确认分开报告。内存或文件可见性不能代替持久确认。首版选择完整事件重建和按次核实，存储根、授权与保留归产品。 |
| `harnesswork/key-designs/transcript-references.md` §§1–2、`goal-method-work/capability-status.md` C05、G02、G05 | 上游已提供受控原库冷读，仍保留部分重复正文，完整审计、迁移与自动执行恢复没有随之交付。引用要核实原会话、分支、祖先及固定版本。同名会话、流式预览和相似文本不可代替原材料。Rust 首版沿 HW02 只核实报告用来源，原库由受信适配器访问。 |
| `goal-method-work/minimum-loop-architecture.md` §§8–9、`harnesswork/goal/implementation.md` GM-06 | 已有受限产品的独进程只读重开记录。目标意图、Work 受理、原库追加和交付决定不共用事务。记录未知须保留不确定性，不能空查重试、恢复授权或自动调用模型。目标历史与当前验收须产品另核。 |

## Rust 缺口和验收界限

核对 `rust/main` 的 `bfef7650a7fc77950061a055e3c6d264e8da15cb`，引用文件逐一核对，见 HW04-D1 的 base.sha256。[HW01](../../design/harnesswork/01-ledger.md) 的 Receipt 和 View 均依赖进程内账本身份。[HW02](../../design/harnesswork/03-attempts.md) 的原报告绑定回执，[HW03](../../design/harnesswork/04-lifecycle.md) 在 Close 时连续登记两个步骤、计划和工作终局。[GO02](../../design/harnesswork/05-series.md) 会先登记受理再尝试启用。只有受理时，工作历史无法推断目标是否仍处于隔离。当前各层都不能跨进程取回这些工作事实。[续接职责](../../design/03-continuation.md) 要求把观察、真实处置、权限与交付分别核实。

| 可独立验收 | 仍需后续实证 |
| --- | --- |
| HW04.1 · S08–09、J23、J33。终端进程从受信宿主另行确认的位置与完整历史重建，限定一个工作。拒绝错账本、错工作、换版、坏尾、错序和残缺封账。查询原操作和各次记录，未知保持待核实。 | 崩溃一致的持久写路径、原仓库与根身份、写者隔离、可证明的最新确认点、失联后接管、跨工作唯一性、全账和多批目标的重建。单项离线记录不能证明其他工作不存在。 |
| HW04.2 · S10、J28–32。重建受理方法和修订、步骤角色、在途操作、取消与终局，当前性另查。重取原受理绑定和所有报告，查历史检查所对应的当前版本。 | 真实 Session 来源和分支祖先、全部证书及副作用清理、目标要求和方法的当前适用性、产品交付、模型和四端实操。J34、J35 与完整任务 B/C 仍需联验。 |

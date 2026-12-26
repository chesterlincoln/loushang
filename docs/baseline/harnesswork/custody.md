# HW05 · 单项工作在本机的保管与确认

[设计提案](../../proposals/work-custody.md) · [评审](../../reviews/harnesswork/custody.md) · [既有重建](../../design/harnesswork/06-rebuild.md) · [验收路径](../system/practice.md)

一份库存检查已经登记派发。执行者可能尚未收到，用户进程断开，服务也可能退出。另一进程要能在原写者停止后从受保护位置核对受理、尝试和派发。若封账写入时失败，需要区分没有提交、末尾不完整、原终局可读但调用者没有收到回执。不得凭空查重做、从内存成功推定持久成功或从工作完成推断目标可交付。

## 依据与取舍

核对 zhnt/loushang 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。以下路径相对 `docs/internals/architecture/`。只读策略、架构和已交付语义说明，未看上游测试、示例或实现，未运行 Python。

| 依据 | 已有能力、限制与 Rust 选择 |
| --- | --- |
| `architecture-overview.md`、`subsystem.md`、`harnesswork/README.md` | 工作层拥有履约权威、事件记录、顺序、重放和终局，产品装配选择实际后端、根、授权和留存。上游承诺分步实现。不能从持久结果推断自动恢复执行。Rust 只在受信装配显式选择时启用本机保管。 |
| `decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md` 第 1–8 项、`harnesswork/key-designs/fact-retention-replay.md` §§3–4、6.5、7、11 | 确认查询已在受限路径实现。活体状态和后端确认分开。追加异常后原持有者持续不可确认。参数错误不致失信。静止历史另核，允许写前失败和已写未收到回执产生不同观察。Rust 复用 HW04 的全部事实，追加的确认信息只标位置和完整性，不复制消息与报告原文。 |
| `harnesswork/key-designs/transcript-references.md`、`goal-method-work/capability-status.md` C05、G02、G05 | 原库来源已有固定引用及受控重读，正文裁剪和全审计仍有缺口。工作持久保管不能替代原库和真实产品的身份、证据、当前性或清理。借用 HW04 的独立核实，不打开 Transcript 或 Blob。 |
| `goal-method-work/minimum-loop-architecture.md` §§8–9 | 目标的保管依赖原受信根、持有者和严格读尾。普通进程内后端不提供同等持久保证。目标意图、单项工作事实、外部处置与交付确认分属不同位置。借鉴锁域和严格读尾的条件，不把 Goal 日志嵌入 Work，也不另建整会话锁域。 |

## 主仓缺口

基准 rust/main `8e030b9532fc2d31995889d91b9c9f39ba8ee7a4`。通过 git archive 只取 `src/harnesswork`、`src/method` 和根工程清单、锁文件，逐项摘要在 HW05-D1/base.sha256。[HW03](../../design/harnesswork/04-lifecycle.md) 约束派发、取消和四项封账。[GO02](../../design/harnesswork/05-series.md) 在启用前记录原受理及目标责任。[HW04](../../design/harnesswork/06-rebuild.md) 的帧和 Mark 可重建工作，用户仍须自行保管，无法判断新追加是否获确认，示例只保存单个位置。已有 Session 存储绑定会话、分支和写者，Hosting 操作用户项目。两者都不能替工作层签发确认。保管不复用其私有路径或向项目源码树写文件。

| 本节点能验收 | 留给后续 |
| --- | --- |
| HW05.1 · P05.2、S08–09、J23、J33。独占两个受信目录，受理前准备，按原账本逐次同步新增事实和独立确认。同位重取、跨工作拒绝、确认故障隔离、无残缺封账。 | 真实产品提供授权及保管位置，独立保存工作关联、操作意图、已知下界，管理工作区范围所有写入口与资源留存。 |
| HW05.2 · J28–33。原进程退出后另一进程按独立身份查已存历史。并发写者被拒，已知下界防止读到更早历史。没收到确认不能重做。 | 多工作目标和 Session 恢复、整个信任域防回退、可写接管、跨库事务、硬件掉电、真实执行方、完整交付、四端及模型验证仍需独立验收。 |

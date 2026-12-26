# HW07 · 单工作冷读的确认索引

[任务与验收](../../proposals/work-index-quality.md) · [复查记录](../../reviews/harnesswork/index-quality.md) · [问题 Q7](../../reviews/system/static-quality.md)

## 工作需求与来源

盘点中断后，查询者保留了较早的确认，需要看当前最后一次交接，也要查清以前是否登记过某一操作。另一位宿主可能要按原账本续写。遗漏旧记录、把残尾报成确认冲突或把错误分组交给续写者都会误导处置。

只核对 zhnt/loushang 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 的公开设计，以下相对 `docs/internals/`。未查 Python 实现、Tests、Examples。

- `strategy/strategy.md`、`glossary/loushang-product.md`、`architecture/architecture-overview.md`、`architecture/subsystem.md` 区分 Product 的装配和资源、Method 的契约、HarnessWork 的履约事实和原存储的证据。
- `architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md` 第 3–8 项及 `architecture/harnesswork/key-designs/fact-retention-replay.md` 约束历史查询、确认与静止冷读。追加失败后不能凭活体投影解除失信。重放不重做外部操作。
- `architecture/goal-method-work/capability-status.md` C05、C06、G02、G05 区分已有的确认与冷读、尚未完成的业务审计和未承诺的自动续跑。没有据此要求 Python 采用 Rust 的本机格式，也没有历史数据互通依据。

## 复查差异

Q7 基于 `31cac9ac4` 的 `src/harnesswork/custody/index.rs` 第 41–151 行。HW06 在 `68cf79934` 已把只读结果改为可受控移交的 Checked，复用一次回放及增量摘要，避免再复制工作帧。核对 `5b97f85e7805b1ba2792cd708d2740e53a1e0847` 和当前 `359bd8f3ce3774e01ada93f24fa1d044e5f24da2`，两者 `src/harnesswork` 树均为 `fe5ca3665fc78422878dd1b0354e2d9e4825c9b3`。

现行 latest 第 49–164 行仍把头、确认链、事实段、下界、历史、合法分组放在同一函数。离线 Crapper 测得 CC 39，含 14 个问号传播、19 个条件、3 个逻辑运算和 2 个循环，已不是旧值 38。风险是更改校验时改变错误顺序，或让未核实的续写状态流出。没有发现需要改变公开行为的证据。保留 [HW04 重建](../../design/harnesswork/06-rebuild.md)、[HW05 保管](../../design/harnesswork/07-custody.md) 和 [HW06 续写](../../design/harnesswork/08-resume.md) 各自的职责。多工作持久接管、跨端授权和业务恢复仍待产品验证。

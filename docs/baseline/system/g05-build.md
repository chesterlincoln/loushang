# G05 · 如何查明实际验证的库

[工程清单](../../work/05-release.md) · [入口提案](../../proposals/g05-build.md) · [QA02 与 QA03 原索引](../../reviews/system/build-isolation.md)

## B1 · 范围

Rust `00a284021407a2e4a837b3dae8a380b382964dd4`，另有未提交的 R2 任务清单与其他在途材料。本次只读核对 `zhnt/loushang` 的 `lane/gui` 工作树，提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，`docs/internals` 无本地差异。其 `strategy/strategy.md` 第 9–17 行要求可验证交付。[上游职责](upstream-scopes.md)与[产品验收](../../acceptance/product.md)提供任务背景。Cargo 构建归属来自 Rust 自身的 QA02 反例。未从 Python 设计获得同类执行器契约，未读取 Python 实现、测试或示例。此项不改变产品行为。

维护者和独立下游要能排除“新程序运行了旧库”。[现有 SDK 脚本](../../../scripts/check-sdk.sh)第 111–112 行已把 target 与中间目录定在本次副本内，保留这一选择。它没有按每次变异和消费出具可核对的库、程序及运行结果。G05 为 G07 的独立使用证据与 G08 的 CI 提供这个入口，前置 G01 仍由集成方核对。无产品端界面。

## B2 · 旧证的适用范围

逐页对照 [QA02 盘点](build-isolation.md)及以下节点的补审段。只核对索引中的范围、版本和结论，未重算原卷、重跑历史产品或授权沿用。七项均已有 2026-12-27 的五席限定补证记录。任何新候选须按输入和适用条件核实，无法证明时只重验相应判断。

| 编号 | 依据与可查事实 | 不能推至 |
| --- | --- | --- |
| B2.1 | [HR06-D2](../../reviews/harness/transition-quality.md) 单写者等价拆分设计与度量归属 | D1 覆盖率、旧变异或当前实现 |
| B2.2 | [HM05-D7](../../reviews/harness/preparation-gate.md) 第 42 件固定 SDK 的 HG1–3 | D6 否决仍保留，I4 未替代实施轮 |
| B2.3 | [HR01-D4](../../reviews/harness/resolve-identity.md) H-01a 与九份输入的 E1–6 | I1 或整包 |
| B2.4 | [AI29-D2](../../reviews/ai/roundtrip.md) E1–4 预检和消费 | 旧同名产物、工具执行 |
| B2.5 | [AI28-D4](../../reviews/ai/catalog-shape.md) E1–5 来源替换与越层误引 | 旧混跑的原因或当前依赖 |
| B2.6 | [HW06-I3](../../reviews/harnesswork/resume.md) 四种创建掩码的实施补证 | 其他宿主或工作执行 |
| B2.7 | [PL05-R1-I2](../../reviews/plugins/skill-roots.md) 长路径夹具的构建归属 | 旧例实际触及特殊文件检查或整包 |

## B3 · 本次最小反例

在 Linux x86_64、Cargo 与 rustc 1.100.1、Python 3.14.8 上，先写独立消费断言，再手动共用输出复现。两个目录内均为 client 0.1.0 只依赖本地 policy 0.1.0，库源时间戳同为 Unix 第 1 秒，唯一业务差异为 `allowed()` 的布尔值。第二份应返回 false，实际仍为 true。两次退出均为 0，第二次库 fresh 为 true，程序 fresh 为 false。首次观察后另用空共享根记录两步摘要，两次库 SHA-256 同为 `6934f0df7b9dde6348418af7186ca2b07afda73dfead79ffa53eba60f2b3bb39`，程序摘要不同。仅说明本机固定工程可发生误命中，不认定 B2 历史错链。对照数据见本次验证材料 red.py 和 red.log。

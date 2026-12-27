# K35-L3 · 让检索命中成为可核实的阅读来源

[任务](../../work/02-domain.md) · [组合设计](../../proposals/k35-study.md) · [评审索引](../../reviews/system/launch.md)

## lane/gui

核对 zhnt/loushang 的 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，仅查公开设计。[工作区工具包职责](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/workspace-tool-pack-boundary.md#L5-L42)区分通用查找、阅读、取消、截断与产品的选择、说明和许可。[工作区操作](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/workspace-operation-boundary.md#L7-L36)没有把用户授权和风险决定交给文件操作层。Rust 沿用这两条边界。没有从上述段落确认原候选跨阶段身份、模型引用核对、累计字节的具体语义或历史格式互通。未读 Python 实现、测试和示例。

## Rust 43cc3aec96b320d24c03f15c3e8c059024fbc12e

1. [I39](../../reviews/system/launch-i39.zip) 与 [D38](../../reviews/system/launch-d38.zip) 已放行[受管检索](../../design/production/10-search.md)。已能核真实观察的 id、一次取原报告，再由宿主本地重读。I39 记录的 E0308 在本基线独立重现。Search::discovery 得到 &Discovery，不能作为 [K36](../../design/production/09-reading.md) 的 &Scope。新开同名范围不接受原 Found。强制外部调用者重新查一次会失去原来源证明。
2. I39 的 C1 及其他席位指出，find_error 的 render 核对了报告号，展示的行号仍来自模型。即使编号真实，复述也可能错。要求显示原报告的位置、标明行号和字节口径，在交付前复核原对象、整文版本及可见范围。
3. [I33](../../reviews/system/launch-i33.zip) 已放行静态清单、Window、行读、[独立文件](../../design/production/08-file-task.md)及别名组合。245810 字节样本只读少数行时仍可能在本机读整篇五次。单次限制不足以约束累计量。[Hosting](../../design/hosting/05-discovery.md) 未提供按任务精确计量的公开读事件。先按已确认上界预留，不能用缓存正文省去核验。
4. [Managed](../../design/harness/37-managed.md) 固定发布的说明、工具及修订。选择变化不能撤回会话已经保存的正文，观察先入账再供下一次采样。仅信任真实交付对象、存储和回执。当前验证静态两阶段，不假设动态扩权、跨主体恢复、旧会话清除或四端传输已经通过。I39 的大仓及空目录与 I10 的分行末点取消缺口仍分别追踪。

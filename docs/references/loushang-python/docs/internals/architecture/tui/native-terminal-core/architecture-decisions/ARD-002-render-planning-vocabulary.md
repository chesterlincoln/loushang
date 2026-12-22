# ARD-002 · 渲染计划的核心概念

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-002-render-planning-vocabulary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-002-render-planning-vocabulary.md)（机器辅助翻译）

## 背景

引用 TUI 渲染循环使用了全逻辑的行缓冲区，前作的行快照，视口跟踪，变更后的行检测，仅附件快速路径以及回退全重排。这些想法对于避免闪烁和滚动历史腐败至关重要。

在 loushang 架构文档中直接使用来源变量名称将使设计也成为实现特有。原生终端核心需要稳定的机制术语，可以引导 Python 实现同时保留引用来源布局中的独立。

## 设计决策

在描述渲染循环时使用术语表中的 commer 规划术语：

- `Current Logical Lines`：当前全逻辑的行渲染结果。
- `Previous Rendered Lines`：上次成功冲出逻辑的行快照。
- `Changed Line Range`：当前和先前的行之间最小变化的行间隔。
- `Append Update`：用于附加新行而不重写前会话记录内容的稳态状态路径。
- `Viewport Top` 和 `Previous Viewport Top`：用于转换成行位置的逻辑行锚到终端游标运动。
- `Logical Cursor Row` 和 `Hardware Cursor Row`：将逻辑内容行跟踪与物理终端游标跟踪。
- `Working Area High-Water Mark`：用于解释过期行和收缩行为的最高制成的行计数。
- `Full Recompose`：从可渲染树上重建完整的逻辑行缓冲区。
- `Full Repaint`：重写运行时从当前逻辑行中管理可见的 UI。
- `Resize Repaint`：在终端宽度或高度变更后重新喷漆完全。
- `Recovery Repaint`：当差值渲染由于非尺寸调整原因而不再安全时，重新喷漆完全。
- `Clear Scrollback`：终端重新油漆策略控制的操作历史清理；默认在尺寸调整再油漆上，在默认 - off 上，在稳定上，在状态差异更新上。
- `Synchronized Flush`：一个终端更新表示一个渲染帧。
- `Cursor Marker`：焦可转换器发出的零宽游标声明。
- `Hardware Cursor Masking`：在终端写时隐藏硬件游标，然后在同步渲染帧后定位并恢复。
- `Viewport-Relative Cursor Placement`：将逻辑游标行映射到带有 `Viewport Top` 的可见屏幕行，并在渲染帧后使用绝对终端游标放置。

## 影响与取舍

- 键设计和实现计划可以在不依赖于引用可变名称的情况下描述渲染行为。
- 测试应该使用 loushang 术语。例如，测试名称应该比与来源变量名称绑定的名称更偏好 `test_changed_line_range.py`。
- 实现可能仍然使用在 Python 中自然存在的本地变量名称，但公共的架构 Docs 应当保留词汇表。

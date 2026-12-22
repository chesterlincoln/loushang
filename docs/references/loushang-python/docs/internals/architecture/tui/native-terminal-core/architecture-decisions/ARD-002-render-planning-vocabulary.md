# ARD-002 · 渲染计划的核心概念

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-002-render-planning-vocabulary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-002-render-planning-vocabulary.md)（机器辅助翻译）

## 背景

参考 TUI 的渲染循环维护完整的逻辑行缓冲区和上一帧的行快照，跟踪视口，检测变化行，支持仅追加时快速更新，并在必要时回退到全量重绘。这些机制能减少闪烁并避免损坏终端滚动历史。

如果架构文档直接沿用参考源码中的变量名，设计就会过度依赖该实现。原生终端内核需要一套稳定的术语，既能指导 Python 实现，又不依赖参考源码的组织方式。

## 设计决策

描述渲染循环时，统一采用术语表中的渲染规划术语。

- `Current Logical Lines` 表示当前完整的逻辑行渲染结果。
- `Previous Rendered Lines` 表示上一次成功写入终端的逻辑行快照。
- `Changed Line Range` 表示当前帧与上一帧之间包含全部变化行的最小区间。
- `Append Update` 是稳定运行时的追加路径，只增加新行，不改写已有会话记录。
- `Viewport Top` 和 `Previous Viewport Top` 是逻辑行锚点，用于将渲染行位置转换为终端光标移动量。
- `Logical Cursor Row` 和 `Hardware Cursor Row` 分别跟踪逻辑内容行和终端中的物理光标位置。
- `Working Area High-Water Mark` 记录已渲染行数的历史最大值，用于判断哪些旧行需要清除以及内容缩短时如何处理。
- `Full Recompose` 从渲染对象树重新构造完整的逻辑行缓冲区。
- `Full Repaint` 根据当前逻辑行重写由运行时管理的可见界面。
- `Resize Repaint` 指终端宽度或高度变化后的全量重绘。
- `Recovery Repaint` 指非尺寸变化导致差量渲染不再安全时执行的全量重绘。
- `Clear Scrollback` 按重绘策略清空终端滚动历史。调整尺寸并重绘时默认启用，常规差量更新时默认关闭。
- `Synchronized Flush` 表示对应一帧渲染结果的一次终端更新。
- `Cursor Marker` 是由获得焦点的渲染对象发出的零宽度光标位置声明。
- `Hardware Cursor Masking` 在写入终端期间隐藏硬件光标，在同步帧写入完成后定位并恢复光标。
- `Viewport-Relative Cursor Placement` 借助 `Viewport Top` 将光标的逻辑行映射为屏幕可见行，在帧渲染完成后使用绝对坐标放置终端光标。

## 影响与取舍

- 关键设计和实现计划可直接描述渲染行为，无须依赖参考实现中的变量名。
- 测试应使用 Loushang 术语。例如，测试名称应优先使用 `test_changed_line_range.py`，不直接取自参考源码中的变量名。
- Python 实现可按语言习惯选择局部变量名，公开的架构文档应沿用术语表。

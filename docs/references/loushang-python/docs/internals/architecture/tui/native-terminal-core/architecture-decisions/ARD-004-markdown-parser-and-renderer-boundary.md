# ARD-004 · Markdown 解析器与渲染器的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-004-markdown-parser-and-renderer-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-004-markdown-parser-and-renderer-boundary.md)（机器辅助翻译）

## 背景

Markdown 是编程助手输出会话记录的主要格式之一。TUI 需要可靠地解析标题、列表、链接、行内代码、强调、删除线、围栏代码块、引用、表格及后续的嵌套内容。继续扩展基于正则表达式的解析器会重复实现 CommonMark 的行为，也很难可靠地渲染嵌套的行内内容和块级内容。

Python 生态中有两个可选方案。

- `markdown-it-py` 是 markdown-it 的纯 Python 移植版，提供 Markdown 词元流和处理语法树的辅助函数。
- Rich 是综合性的终端渲染框架，涵盖 Markdown 渲染、控制台测量、分段渲染、表格、动态显示和主题。

原生终端内核已负责终端尺寸测量、逻辑行排布、逐行差量计算、同步刷新、光标定位及主题标记解析。引入 Markdown 解析器是为了改进内容结构的识别，终端渲染仍由 TUI 运行时管理。

## 设计决策

`loushang.tui` 使用 `markdown-it-py` 作为 Markdown 解析器。

不得将 Rich 作为 `loushang.tui` 的 Markdown 渲染器，也不得让原生终端内核的渲染路径依赖 Rich。

Markdown 解析与渲染的职责划分如下。

- `markdown-it-py` 将 Markdown 解析为词元或语法树。
- Loushang 将解析结果映射为 TUI 自己定义的 Markdown 块级和行内词元。
- Loushang 将这些词元渲染为可安全使用 ANSI 控制序列的逻辑行。
- Loushang 负责测量终端单元格宽度、换行、截断、间距策略、主题标记解析和终端操作规划。
- Rich、Pygments 或后续的其他高亮器只能通过可选适配器使用。适配器不得直接写终端，底层运行时核心也不得在模块导入时加载这些适配器。

## 影响与取舍

- Markdown 行为可以更接近 CommonMark 和令牌基于引用渲染，而不用从头建立解析器。
- TUI 保持单倍径终端写入方和单倍径模型。
- 主题定制仍然基于 `markdown.heading.level2`，`markdown.inline_code` 和 `markdown.link` 等 loushang 令牌。
- 解析器输出可以通过标记下文本，宽度，主题版本和终端能力来缓存。
- 富贵可能仍然可供其他产品层或旧版工具使用，但不属于原生终端核心减值渲染契约的一部分。

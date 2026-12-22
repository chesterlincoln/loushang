# ARD-004 · Markdown 解析器与渲染器的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-004-markdown-parser-and-renderer-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-004-markdown-parser-and-renderer-boundary.md)（机器辅助翻译）

## 背景

Markdown 是 Coding 助手会话记录输出的主要内容格式。TUI 需要可靠地解析标题，列表，链接，内置代码，强调，切换，栅栏代码，引文，表以及未来的嵌套内容。继续生长基于正则表达式的剖面器将重复 CommonMark 行为，使嵌入式内线和块渲染变得脆弱。

Python 生态系统提供了两个诱人的选项：

- `markdown-it-py`：纯的 Python 端口减值它暴露出一个减值令牌流和语法树辅助函数。
- 富：一个宽的终端渲染框架，它包括减值渲染，控制台测量，段渲染，表，实时显示以及主题。

原生终端核心已经拥有终端测量，逻辑行装配，行级 diffing，同步刷新缓冲区，游标放置以及主题令牌解析。Markdown 解析应改进内容结构，而不将终端渲染职责归属从 TUI 运行时转移。

## 设计决策

使用 `markdown-it-py` 作为 `loushang.tui` 的 Markdown 参数。

不要使用 Rich 作为 `loushang.tui` 减值渲染器或者原生终端核心渲染路径的依赖。

Markdown 渲染跟随此边界：

- `markdown-it-py` 将标记降为符号或语法树。
- loushang 映射将输出解析为 TUI-owned 标记下块和内置符。
- loushang 使这些令牌成为 ANSI-safe 逻辑行。
- loushang 拥有单元格宽度测量，包装，截断，间隔策略，主题令牌解析和终端操作规划。
- Rich，Pygments 或任何未来突出显示器只能通过不写给终端的可选的适配器使用，并且不会在模块导入时间被生运行时核心导入。

## 影响与取舍

- Markdown 行为可以更接近 CommonMark 和令牌基于引用渲染，而不用从头建立解析器。
- TUI 保持单倍径终端写入方和单倍径模型。
- 主题定制仍然基于 `markdown.heading.level2`，`markdown.inline_code` 和 `markdown.link` 等 loushang 令牌。
- 解析器输出可以通过标记下文本，宽度，主题版本和终端能力来缓存。
- 富贵可能仍然可供其他产品层或旧版工具使用，但不属于原生终端核心减值渲染契约的一部分。

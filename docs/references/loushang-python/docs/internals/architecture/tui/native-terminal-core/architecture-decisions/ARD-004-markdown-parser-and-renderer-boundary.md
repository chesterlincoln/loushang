# ARD-004: Markdown Parser And Renderer Boundary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-004-markdown-parser-and-renderer-boundary.md)

## Context

Markdown is a primary content format for coding assistant transcript output. The
TUI needs reliable parsing for headings, lists, links, inline code, emphasis,
strikethrough, fenced code, quotes, tables, and future nested content. Continuing
to grow a regular-expression based parser would duplicate CommonMark behavior
and make nested inline and block rendering fragile.

The Python ecosystem offers two tempting options:

- `markdown-it-py`: a pure Python port of markdown-it that exposes a markdown
  token stream and syntax tree helpers.
- Rich: a broad terminal rendering framework that includes markdown rendering,
  console measurement, segment rendering, tables, live display, and themes.

The native terminal core already owns terminal measurement, logical line
composition, line-level diffing, synchronized flushing, cursor placement, and
theme token resolution. Markdown parsing should improve content structure
without transferring terminal rendering ownership away from the TUI runtime.

## Decision

Use `markdown-it-py` as the Markdown parser for `loushang.tui`.

Do not use Rich as the `loushang.tui` markdown renderer or as a dependency of
the native terminal core rendering path.

Markdown rendering follows this boundary:

- `markdown-it-py` parses markdown into tokens or a syntax tree.
- loushang maps parser output into TUI-owned markdown block and inline tokens.
- loushang renders those tokens into ANSI-safe logical lines.
- loushang owns cell-width measurement, wrapping, truncation, spacing policy,
  theme token resolution, and terminal operation planning.
- Rich, Pygments, or any future highlighter may be used only through optional
  adapters that do not write to the terminal and are not imported by the raw
  runtime core at module import time.

## Consequences

- Markdown behavior can move closer to CommonMark and token-based reference
  rendering without building a parser from scratch.
- The TUI keeps a single terminal writer and a single cell-width model.
- Theme customization remains based on loushang tokens such as
  `markdown.heading.level2`, `markdown.inline_code`, and `markdown.link`.
- Parser output can be cached by markdown text, width, theme version, and
  terminal capabilities.
- Rich may remain available to other product layers or legacy tools, but it is
  not part of the native terminal core markdown rendering contract.

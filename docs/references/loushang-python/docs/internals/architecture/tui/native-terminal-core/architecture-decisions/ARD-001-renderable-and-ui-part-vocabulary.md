# ARD-001: Renderable And UI Part Vocabulary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-001-renderable-and-ui-part-vocabulary.md)

## Context

The reference terminal UI we studied uses `Component` for both framework-level render
nodes and product-level visible widgets. That is concise in code, but it is
ambiguous in loushang architecture documents because the same word can mean:

- a low-level render protocol
- a concrete visible UI building block
- a transcript display record renderer
- a product-specific coding UI element

The native terminal core needs terminology that keeps framework contracts,
visible UI pieces, and transcript data separate.

## Decision

Use these canonical terms:

- `Renderable`: the framework-level render protocol. It accepts constraints,
  returns render results, and has no terminal writer access.
- `Container`: a renderable that lays out child renderables.
- `Focusable`: a renderable that can receive keyboard input and declare a cursor.
- `UI Part`: a concrete visible UI building block built from renderables, such as
  composer, status bar, pending queue view, tool execution view, or approval
  prompt.
- `Display Record`: stable or draft transcript data before rendering.
- `Content Block`: nested message content inside a display record, such as text
  or thinking content.
- `Renderer`: logic that converts display records or content blocks into
  renderables, UI parts, or logical lines.
- `Surface`: a temporary interactive renderable hosted by the surface host.
- `Overlay`: a surface presentation mode, not a separate kind of product widget.

Avoid `Component` as a canonical loushang term. It may appear only when quoting
or mapping an external reference system.

## Consequences

- Architecture documents can distinguish render contracts from product-visible UI
  without overloading "component."
- Implementation can still use classes or protocols named however the codebase
  prefers, but public architecture docs should use `Renderable` and `UI Part`.
- Native terminal core spec directories reflect the split:
  - `render-framework/` for renderable, container, focus, surface host, overlay
    stack, and terminal writer contracts
  - `ui-parts/` for composer, status bar, pending queue, selection, approval,
    transcript, and tool execution views
  - `display-records/` for transcript data shapes
  - `renderers/` for markdown, thinking, tool, error, diff, and image rendering

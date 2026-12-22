# ARD-002: Render Planning Vocabulary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-002-render-planning-vocabulary.md)

## Context

The reference TUI render loop uses a full logical-line buffer, a previous-line
snapshot, viewport tracking, changed-line detection, append-only fast paths, and
fallback full redraws. These ideas are central to avoiding flicker and
scrollback corruption.

Using source variable names directly in loushang architecture documents would
make the design too implementation-specific. The native terminal core needs
stable mechanism terms that can guide Python implementation while remaining
independent of the reference source layout.

## Decision

Use render planning terms from the glossary when describing the render loop:

- `Current Logical Lines`: the current full logical-line render result.
- `Previous Rendered Lines`: the last successfully flushed logical-line snapshot.
- `Changed Line Range`: the minimal changed line interval between current and
  previous lines.
- `Append Update`: the steady-state path for appending new lines without
  rewriting prior transcript content.
- `Viewport Top` and `Previous Viewport Top`: logical-row anchors used to convert
  render-line positions to terminal cursor movement.
- `Logical Cursor Row` and `Hardware Cursor Row`: separate logical content row
  tracking from physical terminal cursor tracking.
- `Working Area High-Water Mark`: the highest rendered line count used to reason
  about stale rows and shrink behavior.
- `Full Recompose`: rebuild the full logical-line buffer from the renderable
  tree.
- `Full Repaint`: rewrite runtime-managed visible UI from current logical lines.
- `Resize Repaint`: full repaint after terminal width or height changes.
- `Recovery Repaint`: full repaint when differential rendering is no longer safe
  for a non-resize reason.
- `Clear Scrollback`: terminal-history clearing operation controlled by repaint
  policy; default-on for resize repaint and default-off for steady-state diff
  updates.
- `Synchronized Flush`: one terminal update representing a render frame.
- `Cursor Marker`: zero-width cursor declaration emitted by a focused renderable.
- `Hardware Cursor Masking`: hide the hardware cursor during terminal writes,
  then position and restore it after the synchronized render frame.
- `Viewport-Relative Cursor Placement`: map logical cursor row to visible screen
  row with `Viewport Top` and use absolute terminal cursor placement after the
  render frame.

## Consequences

- Key designs and implementation plans can describe render behavior without
  depending on reference variable names.
- Tests should use loushang terms. For example, test names should prefer
  `test_changed_line_range.py` over names tied to source variable names.
- Implementation may still use local variable names that are natural in Python,
  but public architecture docs should keep the glossary vocabulary.

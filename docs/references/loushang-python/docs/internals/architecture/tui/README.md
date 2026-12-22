# Loushang-TUI Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/README.md)

## Source Entrypoints

Target source entrypoints remain:

- `src/loushang/tui/`
- `src/loushang/harnesstui/`
- `src/loushang/coding/ui/`
- `src/loushang/coding/presentation/tui/`

`loushang.tui` is the generic terminal UI framework. The
[`loushang.harnesstui`](../harnesstui/README.md) composition layer adapts neutral
Harness conversation contracts into reusable TUI interaction.
`loushang.coding.presentation.tui` owns Coding-specific raw event, tool,
history, plain, and screen projection adapters. `loushang.coding.ui` retains
concrete UI state, product surfaces, terminal bindings, and runtime composition.

For status presentation, `loushang.tui` owns the generic status-bar widget and
its layout, styling, invalidation, and rendering mechanics. A shared Harness
status profile belongs to `loushang.harnesstui`; products populate that profile
and retain their own status policy.

Generic settings rows, themes, formatting, and input helpers live in
`loushang.tui.settings`. Reusable Harness-oriented settings pages, model
selection, and surface framing live one layer outward in `loushang.harnesstui`.
Product shells remain responsible for supplying values and applying decisions.

Host clipboard-image acquisition lives in
`loushang.tui.clipboard_image`. This generic capability owns platform fallback,
neutral image bytes and MIME normalization. Product-neutral persistence into a
caller-supplied directory, composer-marker tracking, and prompt-order recovery
live in `loushang.harnesstui.conversation.attachments`. Product shells remain
responsible for workspace-directory policy, UI copy, and conversion into
model-specific attachment values such as `ImagePart`.

Clipboard-image acquisition resolves the host once into an ordered backend
plan behind a common protocol. On macOS, the system `NSPasteboard` adapter is
preferred, with `pngpaste` retained only as a compatibility fallback.

## Transferable Terminal Input

`terminal_backends.NativeTerminalInputReader` owns exclusive cancellable reads
and non-consuming input-boundary inspection. Native adapters preserve partial
decoding/key state across a joined loop/thread handoff: Linux and macOS share
the POSIX UTF-8 reader; Windows polls available console units and retains UTF-16,
extended-key and VT-burst state. HarnessTUI owns when to transfer and arm
submission. See [ARD-009](../decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md).

## Coding UI Residual Boundary

`loushang.coding.ui` is intentionally bounded to product UI composition and
terminal bindings. Its retained owners are the mode/CLI entrypoints, concrete
screen app and surfaces, plain/screen runner bindings, settings-page builder,
input/clipboard policy, run/event context, completion, startup, and hotkey
presentation. Raw intents, action control, model/settings facts, tool/event/
history projection, approval binding, resume discovery, and Session-facing
projection adapters live in their Coding feature Python packages instead.

The `loushang.tui` Python package has a 2,200-line upper-budget gate. This is not
an instruction to move `screen_app.py` into a shared layer: that file
deliberately owns Coding's long-lived transcript presentation, cwd cache token,
glyph/theme mapping, path compaction, tool-output preview, 320-line active-window
policy, and render baseline reset reasons. Those contracts remain covered by
the independent render-performance gate.

Generic terminal diagnostics aggregation lives in
`loushang.tui.terminal_diagnostics`. It combines terminal environment,
capability, and live runtime facts without knowing which product presents the
result. Products decide when and where to expose the formatted text.

Generic playback-suite orchestration lives in `loushang.tui.playback_suite`.
It owns neutral scenario specifications and results, scenario selection,
timing, and artifact dispatch. Product scenario catalogs, command-line runners,
and product-specific playback hosts remain in their Product Adapter Python
packages.

## Screen Transcript Region

The explicit entrypoint `loushang.tui.ui_parts.transcript` owns the generic
incremental transcript region used by full-screen layouts. It owns stable and
transient record caches, committed and draft render segments, streaming
Markdown segment reuse, tail clipping, cache promotion, and bounded eviction.
These are terminal rendering mechanics over `DisplayRecord` values; the module
does not know about Harness conversations, Coding sessions, tools, or products.

Products bind a long-lived `TranscriptPresentation` implementation that
projects presentation-ready records, chooses record width, decorates rendered
lines, and supplies a cache token. Coding therefore keeps its glyphs, theme,
path compaction, tool-output preview, and cwd policy. The presentation object is
not recreated per frame, and the region preserves the frozen cache keys,
segment identities, records-list identity, and streaming call shape.

`loushang.tui.ui_parts.layout.CappedRenderable` owns the corresponding generic
height cap used when the transcript and bottom frame share a screen layout.

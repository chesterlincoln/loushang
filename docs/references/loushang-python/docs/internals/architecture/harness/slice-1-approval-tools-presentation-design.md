# Harness Slice 1 Design: Approval, Tools Core, Presentation

> Rust 版参考摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/slice-1-approval-tools-presentation-design.md)

The [current owner map](current-owner-map.md) and
[tool facade decision](tool-facade-extinction-boundary.md) define module placement.
See [Policy and Approval](policy-approval-redesign.md) for the active approval contract.

## Presentation Boundary

### Harness Owns

`loushang.harness.presentation` owns neutral presentation records and renderer
mechanics:

- `ToolResultPresentation`
- ANSI stripping
- line-ending normalization
- generic text/image-like output extraction by duck typing
- generic line collapse helpers
- `ToolRenderContext`
- `ToolRenderResultOptions`
- `ToolDefinitionResolver`
- `ToolRenderRuntime` state, last-rendered, and invalidation mechanics

Harness presentation records should be neutral. They may describe text,
structured values, file references, or opaque artifact references, but they do
not decide terminal/web widgets or product transcript layout.

Renderer callbacks are optional and fail soft. `ToolRenderRuntime` returns
`None` when a resolver or renderer callback is unavailable or raises, and it
must not treat a failed render as the last rendered value. Product adapters may
log or trace renderer failures, but harness runtime does not own product
diagnostics or UI fallback wording.

## Behavior Preservation

Coding behavior must remain unchanged:

- same default tool set and activation order;
- same concrete tool descriptions and argument schemas;
- same policy allow/deny/ask decisions;
- same approval audit details;
- same terminal/plain transcript rendering text;
- same command catalog and slash command behavior.

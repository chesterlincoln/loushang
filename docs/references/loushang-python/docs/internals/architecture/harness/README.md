# Loushang Harness Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/README.md)

`loushang.harness` is the cross-product substrate that lets product adapters
prepare and run agent work without depending on another product package.

It is intentionally narrower than a product framework and broader than the
initial prepared-run facade. Harness owns product-neutral contracts, helper
engines, registries, and lifecycle shapes that `coding`, `design`, `research`,
`ppt`, `cowork`, and Products supplied or configured by OEMs can share.

Harness may provide explicitly overridable cross-product platform defaults. It
does not own domain content/defaults, product stores, product UI state, method
planning, work event persistence, or AI provider behavior.

## Boundary Summary

Harness may depend on stable `loushang.agent` primitives and the existing agent
loop. `loushang.agent` must not depend on harness. The neutral
`loushang.harness.conversation` core imports neither Agent nor AI. The optional
`loushang.harness.transcript` and the optional
`loushang.harness.session` profile have narrow, separately tested Agent/AI data
dependencies. The exact allowlists are recorded in the
[Agent Transcript Profile Boundary](agent-transcript-profile-boundary.md) and
[Session Runtime Core](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-injection/components/session-runtime-core.md).

Neutral Harness core packages must not import:

- `loushang.coding`
- `loushang.design`
- `loushang.research`
- `loushang.ppt`
- `loushang.cowork`
- `loushang.method`
- `loushang.harnesswork` and its `loushang.work` compatibility facade
- `loushang.tui`

Agent/AI integration packages may import stable public `loushang.agent` and
`loushang.ai` capabilities when their documented contract requires it. They do
not own provider registration, credentials, default model policy, or
provider-specific behavior, and Agent/AI packages must not reverse-depend on
Harness. The exact per-package allowance belongs in that package's boundary
document and import test.

If a harness contract needs to refer to method, work, channel, UI, or product
state, it should carry opaque ids, neutral metadata, or protocol-shaped values.
The product adapter interprets those values.

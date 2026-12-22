# Harness Agent Transcript Catalog Boundary

> Rust 版参考摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-catalog-boundary.md)

[Conversation Persistence](conversation-persistence-refactor.md) defines discovery,
storage and index ownership. The optional Agent profile projects summaries and
queries over conversations. Products choose roots, retention and presentation.

## Extensibility

`SessionSummary` is a common read model, not a closed cross-product schema. A
Product needing domain-specific search or index fields composes its own
projection over the same Native records or supplies another catalog profile.
It must not fork the file discovery, summary, query, or index mechanics merely
to add presentation fields.

Database and remote Store providers can participate through the same provider
binding. Redis is suitable as an optional bounded/rebuildable index, not as the
assumed authoritative full transcript.

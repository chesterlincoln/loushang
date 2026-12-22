# Harness Agent Transcript File Store Boundary

> Rust 版参考摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-file-store-boundary.md)

See [Conversation Persistence](conversation-persistence-refactor.md) for provider,
index and write ownership. Product configuration selects the store and root.

## Binding Contract

At session construction, a Product binds one selected `ConversationStore` and
one `AgentTranscriptProfile` into `AgentTranscriptUnitOfWork`. The standard
`AgentTranscriptSession` owns session-facing transcript operations over that
store: durable commit observation, standard Agent/application records,
annotations, selected-branch context, and idempotent application-message
commit. It does not create a second repository or own Product lifecycle.

## Current Format Policy

The native loader accepts only `ConversationHeader.version == 1` and standard
Agent transcript payload codecs. It rejects old or future envelopes before any
rewrite. A malformed complete record fails; an incomplete trailing JSONL line
is skipped for reads and repaired only by a writable load, following the shared
journal policy.

Current Loushang Session v3 migration is a read-only conversion followed by
atomic `ConversationStore.create` under a new key. The source is never replaced.
Pi, Claude Code, Codex, and other formats remain external importers. The normal
native loader never performs implicit migration.

## Provider Extensibility

The file provider is a reference implementation, not the storage abstraction.
Products, OEMs, or extensions may select a Memory, SQL, Redis, or custom
provider by supplying a conforming `ConversationStore` through the sealed
runtime profile before a session is created. A provider cannot be replaced
after the session binding is sealed. This wave does not implement SQL, Redis,
outbox delivery, or extension-owned persistence providers.

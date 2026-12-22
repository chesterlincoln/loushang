# Harness Context, Compaction, And Journal Foundations

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/context-compaction-journal-foundations.md)

## Decision Summary

Harness will own two related but distinct foundations:

1. `loushang.harness.context` owns opaque context items, grouping, packing,
   compaction contracts, standard planners/strategies, coordination, and
   compaction diagnostics.
2. `loushang.harness.journal` owns generic append-only record storage, codec
   protocols, JSONL framing, file locking, and parent-linked branch graphs.

Context compaction and journal maintenance must remain different operations:

- context compaction changes the bounded projection sent to a model and never
  deletes source journal records;
- a successful context compaction returns an artifact to the Product, which
  decides whether and how to append a domain record such as Coding's
  `CompactionEntry`;
- rebuildable projection indexes are supplied by the follow-on Runtime Data
  Foundations wave; journal-offset checkpoints, destructive journal vacuum,
  and retention remain deferred.

Products choose the compaction trigger, strategy, reducer, persistence
policy, and domain projection. Harness provides usable default mechanisms and
strategies, not only protocols.

## Neutral Context Model

### Context Items

Harness context items carry enough structure for deterministic packing without
understanding their domain payload:

```python
T = TypeVar("T")

@dataclass(frozen=True)
class ContextItem(Generic[T]):
    item_id: str
    kind: str
    content: T
    estimated_tokens: int
    group_id: str | None = None
    priority: int = 0
    pinned: bool = False
    metadata: Mapping[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class ContextBundle(Generic[T]):
    items: tuple[ContextItem[T], ...]
    source_tokens: int
    metadata: Mapping[str, object] = field(default_factory=dict)
```

`kind`, `group_id`, and metadata values are opaque to Harness. A Coding adapter
may use a group for a user/assistant turn or a tool-call/result pair. A Research
adapter may group a claim with its evidence refs. A PPT adapter may group a
slide revision with the artifact state it references.

Harness validates only structural invariants:

- ids are non-empty and unique within a bundle;
- token estimates are normalized to non-negative integers;
- items in one group are contiguous and selected or removed atomically;
- group priority is the maximum priority of its items and any pinned item pins
  the complete group;
- priority or recency controls selection, but the final packed bundle is always
  emitted in original source order;
- pinned groups are never silently removed.

Non-contiguous repeated group ids produce a diagnostic. The first Harness
strategies do not split a group. Products that require split groups implement a
custom planner over the same compaction contracts; Harness should not introduce
a speculative generic split-policy language in this wave.

Harness does not inspect content or decide which product facts deserve
pinning. The follow-on structural salience scorer applies only
Product-supplied weights to neutral item fields and metadata; Products still
own content signals and selection policy.

### Packing

`ContextPacker` owns deterministic selection under a target token budget. Its
input is a `PackingRequest`; its output records selected and omitted ids,
accounted tokens, overflow, and diagnostics.

The first implementation provides:

- stable insertion-order packing;
- priority-first packing with stable ties;
- atomic-group packing;
- mandatory pinned-item handling;
- explicit overflow when pinned content alone exceeds the budget;
- no implicit truncation of an opaque payload.

Payload truncation is performed only by an injected reducer or by a product
adapter that knows the payload type.

## Compaction Model

### Contracts

Compaction is separated into planning, reduction, and packing. Trigger policy
remains a Product decision in the first wave; the existing Harness budget and
usage records provide neutral inputs:

```python
class CompactionStrategy(Protocol, Generic[T]):
    def plan(self, request: CompactionRequest[T]) -> CompactionPlan: ...


class ContextReducer(Protocol, Generic[T]):
    async def reduce(
        self,
        request: ReductionRequest[T],
    ) -> ContextItem[T]: ...
```

The exact public names may be adjusted during implementation, but the
separation of concerns is required. Harness must not call an AI model itself.
The product supplies `ContextReducer`, which may use an AI model, a
deterministic reducer, or a remote service.

`CompactionRequest` carries the target budget, a required
`summary_reserve_tokens` for summary-producing strategies, a previous summary
as an opaque context item, product instructions, overflow behavior, and a
neutral cancellation signal passed unchanged to the reducer.
`ReductionRequest` includes the selected item batch and `max_output_tokens`.
The returned summary item reports its actual estimated tokens.

After reduction the coordinator repacks the summary and retained groups. If the
result still exceeds the target, the configured behavior is explicit:
`report_overflow` or `raise`. The coordinator never silently drops pinned or
newly summarized content to make the assertion pass.

### Standard Strategies

The first wave provides two usable standard strategies plus the packer's
priority selection mode:

1. `RecentWindowStrategy` retains the newest complete groups that fit after
   pinned content. It performs no summarization.
2. `RollingSummaryStrategy` marks one batch of older complete groups for an
   injected reducer, reserves the configured summary budget, and retains the
   returned summary plus recent groups. It may incorporate one previous summary
   item.

Products opt out by not invoking compaction. Priority packing is an ordering
mode of `ContextPacker`, not a second strategy class.

Coding's existing planner is not equivalent to standard RollingSummary. It can
split an oversized turn, separately summarize history and a turn prefix, avoid
tool-result cut points, and rebuild from `first_kept_entry_id`. Coding therefore
keeps a `CodingCompactionStrategy` and reducer adapter in the first wave while
delegating coordinator state and neutral packing contracts to Harness. Standard
RollingSummary is validated by product-neutral fixtures; Coding must not adopt
it until parity is demonstrated.

`HierarchicalSummaryStrategy` is explicitly deferred. It should be added only
after single-batch rolling summaries have production evidence. The first wave
must not build a speculative multi-level memory system.

### Coordinator

The Harness coordinator owns:

- one-active-compaction enforcement;
- caller-supplied reason strings;
- cancellation and status snapshots;
- planner and reducer invocation order;
- diagnostic capture;
- configurable failure behavior: `keep_original` or `raise`;
- verification that the result satisfies the target budget or reports
  explicit overflow.

Cancellation must be observable by both the coordinator and reducer. Before
reduction it returns an aborted result with the original bundle. During reducer
IO, the neutral signal is forwarded and task cancellation is propagated. An
aborted or failed result is never persisted by Harness. Because persistence is
Product-owned, there is no ambiguous "compaction succeeded but checkpoint
failed" transaction inside the coordinator.

It does not own model selection, retry classification, prompts, cost policy,
or product UI status text.

### Compaction Records

Harness-owned records should generalize the reusable part of current Coding
records:

- `CompactionRequest`, including summary reserve, overflow behavior, and a
  cancellation signal;
- `CompactionPlan` with kept, summarized, and omitted item/group ids;
- `CompactionResult` containing the output bundle, token accounting,
  diagnostics, overflow, and abort/error state;
- `CompactionStatus`;
- `ReductionRequest` and an optional `CompactionArtifact` returned to the
  Product for domain projection;
- compaction reasons as open strings or metadata rather than Coding-specific
  enums.

Coding compatibility aliases may preserve existing `CompactionStatus` and
parts of `CompactionPlan` only when constructor fields and behavior can remain
identical. Do not force a false identity alias when Coding's record embeds
`AgentMessage` or transcript-specific fields; use a thin projection adapter.

## Journal Model

### Generic Snapshot

The JSONL engine is generic over product header and record types. It does not
wrap every `SessionEntry` or `EventLogEntry` in a second durable envelope:

```python
H = TypeVar("H")
R = TypeVar("R")

@dataclass(frozen=True)
class JsonlSnapshot(Generic[H, R]):
    header: H | None
    records: tuple[R, ...]
    diagnostics: tuple[JournalDiagnostic, ...] = ()
```

The JSONL engine must support both header-first journals and headerless record
logs. Coding session files keep their first-line session header. Existing Work
event log files remain headerless. Initial adoption must not rewrite existing
files merely to match a new Harness envelope.

### Codec Boundary

This generic journal package owns JSON framing and focused codec protocols, not
concrete payload schemas. Headerless logs must not implement fake header
methods, so header and record codecs remain separate:

```python
class JournalRecordCodec(Protocol, Generic[R]):
    def encode_record(self, record: R) -> Mapping[str, object]: ...
    def decode_record(self, value: Mapping[str, object]) -> R: ...


class JournalHeaderCodec(Protocol, Generic[H]):
    def encode_header(self, header: H) -> Mapping[str, object]: ...
    def decode_header(self, value: Mapping[str, object]) -> H: ...
```

The JSONL engine receives an optional `JournalHeaderCodec`; `None` means the log
is headerless. The Harness JSON-value normalizer supports JSON scalars,
mappings, and sequences. It must not silently serialize arbitrary objects with
`repr()` in durable formats. Unsupported values produce a typed error or
diagnostic chosen by the caller.

At completion of this foundation wave, concrete codec ownership was:

- Coding owns Coding transcript entries, custom messages, model/thinking
  changes, compaction-entry projection, and their compatibility codec;
- `loushang.work` owns `WorkOperation`, `WorkEvent`, and `EventLogEntry`
  encoding;
- future Research/PPT/Design/Cowork packages own their domain record codecs;
- AI owns the stable base-message and message-part codec for AI-owned value
  types;
- Agent owns the extension-message codec protocol and registry that composes
  those base codecs;
- each Product owns codecs for its custom transcript entries and message
  extensions.

The follow-on Agent Transcript Profile supersedes the first item for common
Agent transcript records: it composes stable AI/Agent codecs into a standard
optional profile and migrates Coding to it. Products continue to own only their
domain-specific payload codecs and projections. The generic journal itself
remains unaware of both Agent messages and Product payloads.

Harness may import stable `loushang.agent` value primitives elsewhere, but this
journal design remains opaque and does not import `loushang.ai`.

### JSONL Engine

The shared JSONL engine owns:

- cross-platform shared/exclusive lock mechanics;
- parent-directory creation;
- configurable flush/fsync append;
- atomic rewrite through a same-directory temporary file and replace;
- optional header encode/decode;
- record encode/decode;
- line number and source-path diagnostics;
- configurable invalid-record behavior;
- optional tolerance for a partial trailing line after interruption;
- preservation of original file format and field spelling through the codec.

Encoding, loading, and durability are configuration because the current
consumers do not have identical behavior. A focused `JournalFormatProfile`
controls UTF-8 encoding, newline, `ensure_ascii`, `sort_keys`, and separators.
A `JournalDurabilityProfile` controls sidecar locking, lock modes, flush, and
fsync. A `JournalLoadPolicy` controls header presence, invalid header, invalid
middle records, and a partial trailing line. Coding selects its current required
header + lock + fsync + default `json.dumps` profile. Work selects its current
headerless + no-lock + no-fsync + `ensure_ascii=False, sort_keys=True` profile.
Harness may offer named presets, but the product adapter makes the choice.

Standard load policies are `strict` and `skip_invalid_records`. Coding adopts
the policy that preserves its current behavior: an invalid or missing header is
fatal/recoverable by the Coding facade, while invalid entry lines are skipped.
Work preserves its accepted strict behavior. Work's compatibility codec may
normalize unsupported payload objects with its current `repr()` fallback before
calling the strict Harness JSON writer; Harness itself does not add that
fallback.

The engine must not implement product retention, file naming, session
directories, user-visible recovery messages, or encryption policy.

### Follow-On Index And Deferred Projection Checkpoints

Coding's session index remains a Coding summary/query projection, but the
follow-on Runtime Data Foundations wave moves its versioned JSON persistence,
stale detection, corrupt preservation, and rebuild callback into
`JsonProjectionIndex`. Coding still owns the projection schema, directory
scan, freshness predicate, query, ranking, and index location. Incremental
journal-offset checkpoints and a `CheckpointStore` remain deferred.

A Product may append a domain compaction artifact to its source journal, as
Coding does with `CompactionEntry`. That record remains source history, not a
Harness recovery cache. A future `ProjectionCheckpoint` may cache an opaque
projection at a covered record position, but it must be independently
rebuildable and must not be coupled to the Context coordinator.

## Branch And Fork Mechanics

`BranchGraph` operates on record ids and parent ids. It owns:

- unique-id validation;
- deterministic child indexes;
- root and leaf enumeration;
- path-to-root and ancestor queries;
- lowest common ancestor;
- path selection by any existing node;
- dangling-parent, self-parent, duplicate-id, and cycle diagnostics;
- a fork plan that copies the ancestry path visible from a selected node.

Graph corruption handling is explicit. A strict construction mode rejects
duplicate ids, dangling/self parents, and cycles. A compatible mode emits
diagnostics, uses last-record-wins lookup for duplicate ids, treats dangling or
self parents as roots for tree projection, and cuts a cycle at the first
revisited id during a parent walk. Root and child output preserve source
insertion order. Coding selects compatible mode to preserve accepted behavior
while gaining cycle termination. Harness must never enter an unbounded parent
walk on malformed input.

The graph does not understand messages, claims, slides, artifacts, models, or
work steps. Products decide:

- which record kinds are visible in a product context;
- whether a fork copies records or references an immutable source journal;
- the target journal header and metadata;
- which product state is reconstructed after selecting a branch;
- branch naming, retention, approval, and UI.

Coding's `SessionManager` remains the public product facade. It delegates graph
construction, branch paths, tree topology, and fork record selection to
Harness, while retaining SessionHeader, SessionEntry, label events, context
rebuild, cwd, model/thinking state, file naming, and session summaries.

## Work Adoption

`loushang.work` remains the owner of operations, events, run/plan/step
projections, artifact refs, delivery hints, and Work event schemas. It may
depend on the lower Harness journal engine; Harness must not import Work.

Work adoption should:

- preserve `EventLogBackend`, `InMemoryEventLogBackend`, and
  `JsonlEventLogBackend` public imports;
- route only matching JSONL encode/load/append mechanics through Harness;
- preserve existing field names, ordering, query filters, positions, and file
  format;
- leave Work normalization, in-memory backend, positions, filtering, query,
  replay, subscription, and projection semantics in Work.

The first wave intentionally does not add generic query or subscription APIs to
Harness. Moving only JSONL mechanics is the supported scope, and no Work class
is expected to become a Harness identity alias.

## Product Ownership Matrix

| Concern | Harness | Product / subsystem |
| --- | --- | --- |
| Context item identity and grouping | records and invariants | mapping domain facts/messages to items |
| Token budget | normalization and accounting | model capability lookup and defaults |
| Packing | group-aware deterministic engines and explainable structural salience | content weights, selection, priority, and pinned decisions |
| Compaction trigger | existing budget/usage input records | enablement, trigger and retry policy |
| Compaction planning | standard recent/single-batch rolling strategies | strategy selection and compatibility/custom planner |
| Summary reduction | async reducer protocol, coordination, profile composition, and structural validation | exact prompt text, model, temperature, content rules |
| Compaction persistence | no implicit write | domain artifact projection and journal append |
| JSONL | locking, framing, append/load/recovery | schema, naming, location, retention |
| Branch graph | topology, ancestry, fork selection | state rebuild and product-visible semantics |
| Index/checkpoint | rebuildable JSON projection-index mechanics | projection schema/query/cache policy; journal-offset checkpoints deferred |
| Diagnostics | structural codes and provenance | remediation and user-facing grouping |

Examples of product-specific policy that remains outside Harness:

- Coding preserves tool-call/result pairs, file changes, current model,
  thinking level, and its exact summary prompts;
- Research preserves claims, citations, evidence, source reliability, and
  report revision state;
- PPT preserves the current deck/artifact projection and slide dependencies;
- Cowork preserves unresolved decisions, assigned tasks, and collaboration
  state;
- Work preserves audit events even when a bounded model context uses a compact
  projection.

## OEM And Extension Integration

Compaction is a replacement-style capability at product assembly time. Harness
accepts an injected strategy and reducer. A product or OEM may choose a
standard Harness strategy or supply a custom implementation.

Do not add a `compaction` extension surface in this wave unless the Extension
Runtime has a concrete replacement-slot processing path and policy gate. Direct
protocol injection is sufficient for the initial migration. Extension
packaging can be added later without changing the compaction contracts.

Journal codecs and storage locations are also product-assembly dependencies,
not dynamically replaceable extension hooks by default. A storage replacement
must be selected before a journal is opened.

## Compatibility Requirements

### Coding File Compatibility

The initial migration must preserve:

- Coding session JSONL first-line header;
- all existing camelCase field names and optional-field omission behavior;
- invalid header errors and recovery codes;
- invalid entry-line skip behavior;
- append fsync and atomic rewrite behavior;
- session id, cwd, parent session, leaf selection, labels, and fork outputs;
- the public `loushang.coding.SessionManager` import; the retired
  `coding.store` package is not preserved;
- current compaction triggers, cut points, retained messages, summary payloads,
  and public result behavior when Coding selects its compatibility strategy.

Existing files must open without migration. New files produced through the
adapter must remain readable by the pre-migration Coding codec for the current
format version.

### Work File Compatibility

The initial migration must preserve:

- Work EventLog JSON field names and ISO timestamps;
- append/query/subscribe ordering and position behavior;
- run/session filters and limits;
- existing in-memory and JSONL public constructors;
- additive unknown payload fields.

### API Compatibility

Accepted Coding and Work public paths remain available through thin adapters or
aliases. Internal consumers should import Harness owners directly only for
genuinely Harness-owned records and mechanisms. Compatibility must not preserve
a second implementation.

## Dependency Direction

The target direction is:

```text
Coding compaction/session/store adapters -----> loushang.harness.context
                                         \----> loushang.harness.journal

loushang.work event-log adapter --------------> loushang.harness.journal

future product adapters ----------------------> both Harness packages
```

Forbidden directions:

```text
loushang.harness.context -> coding / work / method / TUI / AI / products
loushang.harness.journal -> coding / work / method / TUI / AI / products
loushang.harness         -> product codecs or product storage policy
```

Harness context and journal packages may depend on Python standard-library
types and existing Harness diagnostics. Context may use existing Harness budget
records. The journal package must not depend on context; compaction artifacts
are Product-owned values so the two mechanisms remain independently reusable.

## Non-Goals

This wave does not:

- move product summarization prompts or model calls into Harness;
- define one universal transcript payload schema;
- move WorkEvent, MethodPlan, ArtifactRef, or product domain records;
- persist or delete model context implicitly;
- introduce a journal-offset projection checkpoint store;
- define a generic compaction-trigger protocol before another trigger shape is
  understood;
- implement destructive journal vacuum, retention, encryption, remote storage,
  replication, or a database;
- implement hierarchical memory, vector search, long-term user profiles, or a
  memory product;
- move Coding UI, commands, export formats, session naming, or query relevance;
- move Agent/AI message serialization without an accepted AI-layer owner;
- add extension surface types without a working injection path.

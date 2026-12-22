# Runtime Profile Resolution And Binding

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-injection/components/runtime-profile-resolution.md)

## Internal Module Ownership

`loushang.harness.runtime.profile` is the stable public facade. Its private
implementation modules have one-way responsibilities:

- `_profile_types` owns declarations, diagnostics, resolved values, and the
  current snapshot codec;
- `_profile_admission` owns Product grants, admission results, and admission
  policy;
- `_profile_resolution` owns deterministic source/selection ordering and pure
  plan-to-profile resolution;
- `_profile_binding` owns factory/disposer types, registries, live creation,
  rebind, rollback, leases, and disposal;
- `_profile_standard` owns standard capability slots.

Admission, resolution, binding, and standard slots may depend on profile types.
Binding and resolution do not depend on each other, and types do not import the
higher-level policy or lifecycle modules. Snapshot remains with profile types
until it develops an independently versioned evolution path.

## Data Model

`ProductRuntimePlan` contains a Product identifier, declared
`RuntimeCapabilitySlot` values, and Product baseline
`RuntimeCapabilitySelection` values. Each slot declares:

- its stable string key;
- `single`, `exclusive`, `ordered`, or `append_only` shape;
- process, tenant, workspace, session, turn, or channel scope;
- a `sealed` or `turn` refresh boundary; and
- the allowed sources (`product`, `oem`, `extension`, `session`).

Every selection is pure data: slot, implementation key, positive
implementation version, integer priority, and strict JSON-object
configuration. It never contains a callable, a connection, a credential, a
provider instance, or a Product object.

A `RuntimeCapabilitySlot` is not automatically a top-level Capability graph
node. Slots such as `prompt.sections`, `tool.packs`,
`interaction.side_question`, and `context.compaction` are currently useful
owner-private Binding Facets. Their resolved selections and snapshots remain
authoritative for factory binding while `harness.resources` or
`harness.session` projects the aggregate top-level Capability state.
That future aggregate Mount does not force all of its internal facets into one
scope or refresh generation: it may hold explicit leases or stable references
to broader-lived facets, while focused profile generations remain
authoritative for internal refresh.

The first shared vocabulary is deliberately limited to these neutral slot
identifiers:

| Slot | Shape | Variation semantic | Refresh | Intended contract owner |
| --- | --- | --- | --- | --- |
| `conversation.store` | single | Exclusive Replacement | sealed | `harness.storage` |
| `agent.transcript_profile` | single | Exclusive Replacement | sealed | `harness.transcript` |
| `context.compaction` | single | Exclusive Replacement | turn | `harness.context` |

The vocabulary does not import or prescribe an implementation. A Product can
bind a memory, file, database, or OEM store factory only when its plan and
policy allow it. Database, Redis, and index providers remain non-authoritative
until their own storage contracts are accepted (PDRI-006, PDRI-007).

## Resolution And Authority

`RuntimeProfileResolver` receives a Product plan plus layers that the Product
has already authorized. It applies a fixed source order:

```text
product -> oem -> extension -> session
```

Within a source, layers sort by integer priority and then `layer_id`; selections
sort by priority, implementation key, version, and canonical JSON
configuration. The resolver never uses discovery order or factory side
effects.

- A `single` or `exclusive` slot retains only the final authorized selection
  under the declared source/layer/selection precedence. When its variation
  semantic is Exclusive Replacement, that selected implementation is the only
  active provider.
- An `ordered` slot replaces an earlier selection with the same
  `(implementation, version)` identity while retaining a deterministic
  sequence for distinct identities.
- An `append_only` slot retains every authorized selection, including repeated
  identities, in deterministic order.
- An undeclared slot, forbidden source, duplicate source/layer identity, or
  ambiguous single selection fails with `RuntimeProfileDiagnostic` values.
- Missing required slots and failed bindings fail rather than falling back
  implicitly.

`RuntimeCapabilitySlot.variation_semantic` separately declares
`aggregate_contribution`, `ordered_interception`, or `exclusive_replacement`.
Non-Product or multi-value surfaces must provide it, and the slot constructor
rejects shape/semantic combinations that cannot be executed by the generic
resolver and binder.

The resolver accepts `RuntimeProfileLayer` data; it does not decide whether a
particular extension is trusted. Extension manifests, permissions, dependency
checks, OEM trust, and Product policy must complete before a layer is passed
to the resolver (PDRI-003, PDRI-009).

The resolver also does not turn Product, OEM, Package, Plugin, or Extension
identities into graph nodes. Candidate acceptance, rejection, deterministic
loss, and selection belong in a structured resolution trace. Only the final
Capability dependencies enter the plan DAG, and only successfully bound
Capability instances enter the live Mount Graph.

## Snapshot And Resume

`ResolvedRuntimeProfile.snapshot()` produces `RuntimeProfileSnapshot` schema
version 1. The JSON form records the Product, slot shape/scope/refresh boundary,
variation semantic, selected implementation key/version/configuration, and
source-layer provenance. The variation field is an additive schema-v1 field:
legacy snapshots without it remain readable and Product resume validation
normalizes them against the current declared slot contract.
`RuntimeProfileSnapshot.from_json()` validates that the payload is strict JSON
and rejects boolean or malformed version values.

The snapshot is evidence of what a current Loushang session used; it is not a
factory registry and is not an implicit compatibility importer. Native load
continues to accept the current Loushang format only. Pi, Claude Code, Codex,
or historical Loushang formats require explicit external or native migration
paths rather than permissive profile fallback (PDRI-008).

## Binding Lifecycle

`RuntimeCapabilityRegistry` registers exact `(slot, implementation, version)`
factories. `RuntimeProfileBinder` creates an entire profile in declared slot
order, disposes already-created values in reverse order when a later factory
fails, and exposes values only through `RuntimeProfileBinding`.

For a turn-safe rebind, the binder creates every replacement before disposing
the previous values. A creation failure leaves the previous binding current.
After a successful swap, `RuntimeBindingState` invalidates prior leases, so a
stale callback cannot access a new session binding accidentally.

`sealed` slots, including the initial store and transcript slots, cannot be
rebound during a session. `exclusive` slots are always sealed. `turn` slots
may only rebind through the explicit turn-boundary operation. If a disposer
itself fails after replacement creation, the binder reports the error and
does not publish the new profile; a capability-specific factory must make its
own disposer idempotent because a partially disposed external resource cannot
be made transactionally atomic by this generic layer (PDRI-005, PDRI-006,
PDRI-010).

Declared scope describes ownership and future pooling boundaries. This first
implementation binds an explicit resolved profile and intentionally does not
add a process-global cache or automatic cross-tenant reuse.

## Accepted Mount-Graph Finalization Target

The current binder creates an explicit profile in full and its `rebind`
operation supports only declared turn-safe changes. It must not be described as
the future Mount-graph finalizer: sealed-slot protection is correct after
publication, while construction finalization occurs before the Session graph
is published or sealed.

The accepted target adds separate owners above the focused profile machinery:

| Owner | Target responsibility |
| --- | --- |
| graph planner | pure Capability dependency closure, topology, phase/scope validation, and diagnostics |
| graph binder | bootstrap-closure bind, binding-signature reconciliation, delta creation, rollback, and reverse disposal |
| graph runtime | live Mounted Capability generations and leases |
| graph projector | redacted snapshots, explanations, dependencies, dependents, and impact paths |

Bootstrap binds only the transitive closure required for data-only discovery.
After Extension declarations are admitted and internal facets resolve, final
construction reuses every unchanged binding signature and creates only new or
changed nodes. It publishes and seals the final graph atomically. An unchanged
Capability must not bind twice merely because discovery occurs between
bootstrap and Session construction.

The Runtime Profile snapshot is necessary selection evidence but is not by
itself a complete reusable-node signature. The graph binder must also include
compatible contract versions, selected factory identity/version, dependency
requirements, relevant provenance, and an owner-supplied deterministic
fingerprint of binding-context inputs such as persistence mode, Session path,
workspace identity, and referenced-runtime generation. If those inputs cannot
be completely fingerprinted, the target binder must construct a new node.

Failure or cancellation before atomic publication preserves the previous
generation and reverse-disposes the newly created delta. Once abort cleanup
begins, another cancellation request cannot skip owned cleanup.

Selection diagnostics, graph-plan diagnostics, and binding lifecycle facts are
separate projections. A global mutable DAG manager or a graph-wide arbitrary
object lookup remains prohibited.

## Non-Goals

- No plugin discovery, trust evaluation, permission granting, or OEM loader.
- No dynamic migration or hot swap of durable stores/transcript schemas.
- No universal memory, compaction prompt, artifact, model, auth, or
  presentation policy.
- No persistence of callables, live clients, credentials, or provider state.

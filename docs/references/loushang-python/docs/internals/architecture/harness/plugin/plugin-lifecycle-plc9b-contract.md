# Plugin Lifecycle PLC9B Safe Package Boundary Contract

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9b-contract.md)

## First Principles

1. Untrusted bytes are data, never a pathname, command, module, or build plan.
2. Each writable root has one owner. The Package transaction owner owns the
   acquisition/quarantine root and passes an already-verified candidate
   capability to the immutable-store owner; neither side reopens a caller path.
3. Authentication, provenance, content integrity, archive safety, dependency
   closure, and runtime admission are distinct claims with distinct evidence.
4. Validate the complete recursive artifact graph before making any revision
   selectable. A valid leaf does not make an incomplete closure valid.
5. Publication is immutable and digest addressed. Selection changes only from
   a durable receipt over the exact published set; a directory appearing is
   not a commit.
6. Every budget is checked while consuming input. A post-extraction size check
   cannot contain an archive bomb.
7. Recovery proves or repeats an idempotent transition. It never guesses that
   an interrupted operation succeeded and never falls back to an unsafe peer.
8. One ingress/classification authority and one transaction owner gate every
   CLI, RPC, Session, startup, and direct materializer route. Transport shape
   and a caller-supplied “non-Plugin” boolean confer no authority.

## Ownership And Dependency Boundary

The accepted dependency direction is:

```text
CLI / RPC / Session / startup / direct compatibility adapter
  -> one Package lifecycle ingress + classification authority
     -> Plugin-bound or indeterminate: PLC9B Package lifecycle owner
        -> per-artifact Source Authority byte/provenance port
        -> owner-created quarantine + verified-candidate capability
        -> narrow retention-pin port
        -> neutral artifact staging + designated Plugin-root publication
        -> atomic committed-set manifest + durable Package commit receipt
     -> non-Plugin: separately accepted non-Plugin authority only

management command -> Package commit-admission port -> exact designated root ref
                   -> PluginRevisionStore returns short-lived verified handle
PluginPackageLifecycleLedger <- narrow retention evidence port
```

The single PLC9B Package lifecycle owner belongs in
`loushang.harness.resources.packages`, where Package acquisition and storage
composition already live. It does not belong in `foundation`, a transport, a
Product adapter, `plugin_management`, a source backend, or the public
`loushang.plugin` author SDK.

Ownership is deliberately split only at stable evidence boundaries:

| Boundary | Sole authority | Explicit non-authority |
| --- | --- | --- |
| Package lifecycle ingress/classification authority | classify one typed request as `plugin_bound`, `non_plugin`, or `indeterminate`; bind the decision to owner revisions and an input fingerprint | transports cannot classify, submit a boolean, inspect an archive, or choose a fallback |
| Source Authority port | authenticate one root or dependency origin and return versioned provenance, expected content identity when available, and a bounded byte stream | cannot choose a filesystem path, extract, resolve dependencies, publish, bind, enable, or delete |
| PLC9B Package lifecycle owner | own quarantine, enforce every budget, inspect/extract, verify every wheel and recursive node, coordinate pins/staging/commit, journal phases, and issue the final receipt | cannot execute package code, mutate desired enablement, invent Source provenance, or delete live revisions |
| neutral artifact store evolution | consume pinned verified-candidate capabilities and issue `VerifiedArtifactRefV1` values only for inert dependency trees | cannot store or designate the Plugin root, commit a graph, authenticate Sources, verify closure, decide desired state, or return a selectable live handle |
| `PluginRevisionStore` evolution | consume the designated root candidate and issue one `PluginRevisionRefV1` bound to Installation/Plugin identity | current digest/source-only `reopen` and final-namespace `publish` do not satisfy Package commit admission; the store does not own dependencies, committed sets, Source authentication, closure, or desired state |
| closure-v2 evidence owner | bind every recursive node to its source, acquisition, wheel-verification and publication evidence plus the exact resolution environment | v1 replay records are not upgraded or reinterpreted as recursive evidence |
| Package commit-admission port | prove that a designated `PluginRevisionRefV1` is the root of one exact `CommittedPackageSetRefV1` for the request/operation, Product/scope, Installation/Plugin, and closure digest | cannot admit a dependency as root, mix refs from another set/operation/scope/Plugin, accept raw digests, mutate desired state, or return an uncommitted/staged object |
| narrow retention port over `PluginPackageLifecycleLedger` | obtain/transfer/release transaction and dependency pins for the exact root and dependency set | Package owner does not import the concrete ledger; the ledger does not acquire, extract, publish, select, or erase artifacts |
| management application | verify commit admission, reopen an exact stable ref, and consume it in a separately authorized install/update command | does not accept mutable source paths, raw digest/source pairs, live handles in durable records, or infer success from publication alone |

Source-specific adapters may perform network or local-source reads only behind
the Source Authority port. The Package owner supplies the write sink and
budgets; adapters stream bytes into that sink and return provenance. They never
receive the quarantine pathname. The sink distrusts adapter-supplied filenames,
media types, sizes, digests, and dependency claims until it verifies them.

## Single Classification Authority

The future Package lifecycle ingress accepts the original command, source
locator, Product/scope, authenticated caller context, and requested Package or
Plugin identity. It does not accept a classification result from the caller.
Its versioned `PluginBoundPackageClassificationV1` evidence contains:

- exactly one decision: `plugin_bound`, `non_plugin`, or `indeterminate`;
- the canonical request fingerprint and canonical Source identity without
  credentials, URL query, or fragment;
- every basis fact and its owner revision: explicit Plugin command intent,
  existing Plugin binding/history, configured Source kind, accepted independent
  non-Plugin authority, and policy revision; and
- decision revision, expiry/recheck rule, and classifier schema/epoch.

Explicit Plugin intent or existing Plugin binding/history is `plugin_bound`.
Only evidence from a separately accepted non-Plugin authority can yield
`non_plugin`. A filename, URL suffix, caller flag, missing binding, current
manifest, or Source backend cannot do so. Everything else is `indeterminate`.
An indeterminate request may enter the PLC9B owner for bounded inert inspection
when policy explicitly permits; otherwise it returns
`package_target_classification_indeterminate`. It never enters the legacy
installer, and inert inspection never hands bytes to that installer afterward.

Every route uses the same classification vector. The Package owner rechecks the
classification fingerprint before acquisition and before committed-set
publication. Changed or expired owner facts produce
`package_target_classification_changed`; they cannot be patched by a transport.

## Versioned Evidence Model

The names below freeze record responsibilities, not Python API names. Runtime
types are intentionally absent in PLC9B.0.

| Evidence | Required immutable facts |
| --- | --- |
| Plugin-bound classification v1 | request fingerprint, three-way decision, basis facts with owner revisions, policy revision, recheck rule, classifier epoch, and redacted canonical Source identity |
| authenticated source envelope v1 | operation/node identity, canonical credential-free source identity, origin kind, authentication decision and authority identity, requested locator digest, expected artifact digest if declared, redirect policy, policy revision, capture time, and schema version |
| bounded acquisition receipt v1 | node identity, envelope fingerprint, actual byte digest/count, request/redirect/time budgets, termination disposition, owner sink identity, and source-adapter result; no source pathname or secret |
| quarantine receipt v1 | owner root identity, private operation-directory identity, every byte/entry/path/parser/memory/time/closure/solver budget and consumption, platform normalization profile, attempt epoch, and creation phase |
| verified wheel artifact v1 | canonical distribution name/version, wheel filename and compatible tags, artifact digest/size, canonical metadata digests, complete RECORD verification, and extraction-tree digest |
| verified closure plan v2 | designated root identity and role, every recursive node's canonical project identity, source-envelope fingerprint, acquisition-receipt fingerprint, wheel-evidence fingerprint, artifact/tree digests, normalized requirements, selected edges, markers, environment fingerprint, canonical order, counts, and prepublication graph digest; no stable refs yet |
| dependency closure node v2 | one immutable node constructed after staging from the corresponding verified-plan node plus exactly one typed stable publication ref and its store identity |
| dependency closure lock v2 | designated root node, every recursive immutable node, directed edges, marker evaluation, exact resolution-environment fingerprint, canonical order, node/set counts, and final graph/set digest |
| typed stable refs v1 | `VerifiedArtifactRefV1` is a neutral dependency-only artifact ref, `PluginRevisionRefV1` is the designated Installation/Plugin root's only physical stable ref, and `CommittedPackageSetRefV1` binds exactly one root plus dependency refs to the request/operation, Product/scope, identities, closure digest, and commit revision |
| retention-pin receipt v1 | operation/attempt, exact root and dependency candidates, pin kind/owner revision/lease, acquisition/release/transfer state, and recovery identity |
| retention handoff receipt v1 | handoff identity/receipt fingerprint, committed Package operation/receipt, exact transaction/dependency pin sets, desired command identity and expected revision, attempt epoch, state/revision, durable desired receipt when committed, and replay identity |
| immutable publication receipt v1 | operation/request identity, Product/scope and Installation/Plugin identities, classification and quarantine fingerprints, designated-root role/ref, complete closure graph/set digest, exact typed stable refs (never live handles), committed-set ref, retention-pin evidence, store/root identities, phase sequence, and commit revision |
| Package lifecycle status/failure v1 | subject kind/id, operation/request fingerprint, phase, attempt epoch, terminal disposition, evidence references, stable failure code/stage/retryability/retry domain/operator action, redacted bounded details, and status revision |

`PluginDependencyClosureLock` v1 remains replay-only and keeps its existing
meaning: final package-tree digest plus installed `name==version` facts. A v1
record never satisfies PLC9B recursive verification, and no reader may decode
v1 bytes as closure v2. An unsupported future evidence version fails closed.

PLC9B v1 identities use lowercase hexadecimal SHA-256 over strict UTF-8 JSON:
sorted object keys, no duplicate keys, no floats, no insignificant whitespace,
and exact non-secret strings. Wheel `RECORD` accepts `sha256`, `sha384`, or
`sha512`; weaker/unknown algorithms fail closed, and an empty hash/size is
allowed only for the RECORD file and its explicitly permitted signature files.
The resolution environment covers every input that can change marker or wheel
compatibility selection. Canonical distribution names are compared after the
same specified normalization, and two artifacts that normalize to one name are
a terminal conflict, never a cycle-tolerant or last-writer-wins choice.

Closure evidence has two construction edges. `closure_verified` freezes the
complete `VerifiedClosurePlanV2` before publication and proves all Source,
artifact, resolution, and graph facts without pretending stable refs exist.
After every candidate is staged, the owner constructs every immutable closure
node and `DependencyClosureLockV2` once from the plan plus typed refs. Digested
evidence is never patched in place. The Package owner then writes the sole
`CommittedPackageSetRefV1`; neutral and Plugin-root stores retain authority only
over their respective typed refs.

There is no second physical root publication: the root closure node contains
exactly one `PluginRevisionRefV1` and its `PluginRevisionStore` identity, while
every dependency node contains exactly one `VerifiedArtifactRefV1` and neutral
store identity. The Package owner coordinates transaction retention across the
set and cleans only its quarantine; each store owns ref integrity/reopen, and
PLC9D later owns pin-authorized physical deletion through those store owners.

## Owner Transaction And Recovery

The durable phase machine is monotonic:

```text
accepted
  -> classified
  -> acquiring
  -> acquired
  -> inspecting
  -> extracted
  -> resolving_closure
  -> closure_verified
  -> transaction_pinned
  -> staging
  -> set_published
  -> committed
```

`rejected`, `cancelled`, and `committed` are terminal operation dispositions.
`retryable_failure` terminates only one numbered attempt. A retry of the same
operation/request fingerprint obtains a greater attempt epoch and resumes from
the last proved evidence; changed input is
`package_operation_identity_conflict`. The request fingerprint binds command,
Product/scope, canonical credential-free Source identity, requested identity,
classification/policy revisions, quota profile, and resolution environment.
Once acquisition wins its compare-and-swap, all later attempts must reproduce
the same actual artifact digest and evidence chain.

- `accepted` records the fixed request fingerprint before untrusted bytes enter
  the owner sink; `classified` records the single authority decision.
- `acquiring` through `closure_verified` operate only in an owner-created,
  private, identity-pinned quarantine. Every archive entry is normalized and
  authorized before any object is created.
- `transaction_pinned` obtains a versioned transaction pin over the root and
  every dependency before anything enters a store namespace.
- `staging` gives the immutable store only a pinned verified-candidate
  capability, not a pathname. Staged refs are owner-private and cannot be
  reopened by management or the current digest/source API.
- `set_published` is one atomic committed-set manifest over the complete graph.
  A crash before that edge leaves only staged, unselectable content. Recovery
  revalidates staged identity and either advances the same set or transfers it
  to evidence-backed cleanup. Directory existence alone is never admission.
- `committed` durably binds the set manifest and transaction pin. The read-only
  Package commit-admission port is the only route from a designated root ref to
  a short-lived `VerifiedRevisionHandle`. Admission checks the request and
  operation fingerprints, Product/scope, Installation/Plugin identities,
  designated-root role/ref, exact committed-set identity, and closure/set
  digest. A dependency, a ref from another set, or a wrong operation, scope, or
  Plugin fails without reopening any store object.
- A later desired install/update uses one durable `RetentionHandoffReceiptV1`
  state machine: `opened -> dependency_pinned -> desired_committed -> settled`
  (or `aborted` before desired commit). It first obtains the exact dependency
  pin set under the handoff identity, then commits desired state with an
  expected-revision CAS, then presents that durable desired receipt to the
  retention port. Only after the retention owner atomically records `settled`
  may it release the transaction pin. There is no cross-owner atomic claim: a
  crash before desired commit leaves the transaction pin plus any acquired
  dependency pins; a crash after desired commit leaves both complete pin sets;
  replay from any edge converges to the exact set and never creates a zero-pin
  gap. A rejected desired CAS aborts/releases only dependency pins and retains
  the transaction pin. Stale receipts and concurrent replay cannot release or
  widen either set. Rejection, cancellation, or never-selected
  publication keeps the transaction pin visible to the same recovery state
  machine. PLC9D owns physical artifact deletion; PLC9B owns bounded quarantine
  cleanup and cannot silently drop retention evidence.

Slow Source I/O, parsing, hashing, and extraction never hold the journal lock.
Before creating a quarantine, each attempt reserves bytes/count against the
global quota and obtains a unique, owner-created, isolated directory plus a
bounded lease/fencing epoch. A stale attempt can write only inside that exact
directory until its lease/deadline and cannot write a newer attempt's directory
or any staged/publication namespace; its bounded residue remains charged until
rooted cleanup succeeds. Every phase append is
an expected-phase compare-and-swap over `(operation, request fingerprint,
attempt epoch, prior journal revision)`. A stale worker cannot append, renew a
lease, stage, publish a set, or commit after a newer recovery attempt has won.
No owner holds its lock while calling another owner, performing I/O, or waiting
on a lease. Publication and later selection are two distinct lock-free sagas:

1. The Package owner performs and releases its operation-phase CAS; calls the
   retention port to acquire the transaction pin and waits for that owner to
   release; calls stores in canonical `(store identity, typed ref)` order, each
   store holding and releasing only its own lock; performs/releases the
   committed-set CAS; then performs/releases the operation `committed` CAS and
   returns the receipt. It never calls the desired application.
2. A later management command first passes commit admission, calls the retention
   owner to acquire exact dependency pins and record `dependency_pinned`, calls
   the desired owner for its expected-revision CAS after the retention call has
   returned, then calls the retention owner again to record `desired_committed`
   and `settled` and release the transaction pin. Rejection calls that same
   retention owner to record `aborted` and release only dependency pins.

No cross-owner locks are nested, and every critical section is bounded.
Concurrent same-input attempts converge; different input rejects; an existing
digest is reusable only after exact candidate, set-membership, and store-identity
revalidation.

## Status, Diagnostics, And Operator Actions

`PackageLifecycleFailureV1` is a closed, versioned application record. It
contains `code`, `stage`, `retryable`, `retry_domain`, `operator_action`,
`subject_kind`, `subject_id`, `operation_id`, `evidence_ref`, and bounded
redacted details. Subject kind is versioned and routes a typed command to the
exact operation, handoff receipt, or cleanup tombstone; a handoff subject id is
its handoff identity plus receipt fingerprint. `retry_domain` is exactly one of
`none`, `operation`, `handoff`, or `cleanup`; cleanup retryability never
reopens or retries a terminal operation. `operator_action` is exactly one
of `none`, `retry`, `repair`, `upgrade_runtime`, `offline_restore`, or
`review_policy`. The initial code set is:

| Code family | Retry/action rule |
| --- | --- |
| `package_target_classification_indeterminate`, `package_target_classification_changed` | terminal for this request; review policy or submit a new request after owner facts change |
| `package_source_unauthorized`, `package_source_provenance_changed` | terminal; review policy/source authority |
| `package_acquisition_limit_exceeded`, `package_operation_timed_out` | retryable only when no acquired digest won; otherwise terminal for the same request |
| `package_acquisition_digest_mismatch`, `package_artifact_identity_changed` | terminal security failure |
| `package_archive_malformed`, `package_archive_path_rejected`, `package_archive_name_collision`, `package_archive_entry_type_rejected` | terminal artifact rejection |
| `package_resource_limit_exceeded`, `package_wheel_metadata_invalid`, `package_wheel_record_invalid`, `package_artifact_type_rejected` | terminal artifact rejection; a new artifact requires a new operation |
| `package_closure_artifact_invalid`, `package_closure_conflict`, `package_closure_evidence_unsupported` | terminal for the graph/evidence version |
| `package_publication_root_untrusted`, `package_publication_collision`, `package_commit_admission_denied` | terminal security failure; repair never overwrites or admits an uncommitted ref |
| `package_operation_interrupted` | retryable with a greater fenced attempt epoch |
| `package_attempt_stale` | terminal local refusal for the stale attempt; retry/recovery continues under the already-winning operation identity |
| `package_quarantine_cleanup_retryable` | terminal operation plus retryable owner-root cleanup substatus; retry domain `cleanup`, operator action `repair` |
| `package_operation_identity_conflict` | terminal; caller must use a new operation identity |
| `package_operation_cancelled` | terminal and operator-requested; a retry is a new operation |
| `package_retention_handoff_interrupted` | retryable fenced replay of the same handoff receipt; exact pins remain visible |
| `package_desired_revision_conflict` | terminal handoff abort; desired state and transaction pin remain unchanged |
| `package_retention_handoff_stale` | terminal caller refusal with no journal or pin mutation |
| `package_runtime_epoch_unsupported` | terminal in-process; upgrade runtime or offline restore |
| `package_route_unavailable` | terminal while PLC9B is disabled; never invokes a peer installer |

The retry policy is independently machine checked. `conditional` becomes true
only when the named condition is proved by the failure evidence; transports do
not reinterpret it. A typed retry requires the matching subject kind/id and
never falls through to another domain.

<!-- plc9b-retry-policy:start -->
```text
selector | retryability | retry_domain | retry_action
package_acquisition_limit_exceeded | conditional:no_acquired_digest | operation | retry
package_operation_timed_out | conditional:no_acquired_digest | operation | retry
package_operation_interrupted | true | operation | retry
package_retention_handoff_interrupted | true | handoff | retry
package_quarantine_cleanup_retryable | true | cleanup | repair
package_attempt_stale | false | none | none
package_retention_handoff_stale | false | none | none
default | false | none | none
```
<!-- plc9b-retry-policy:end -->

Every transport projects the same record without changing the code or
retryability. CLI emits the code, operation id and evidence reference and exits
`1`; exit `2` remains parser/usage failure and `130` remains user interruption.
RPC returns the record as its structured command error. Session raises one typed
Package lifecycle application error carrying the record. Startup emits the same
diagnostic and aborts configuration for Plugin-bound or indeterminate input; it
cannot silently continue with a missing Plugin. Query returns
`PackageLifecycleStatusV1`; retry, cancel, and repair are typed owner operations,
not transport-local mutations.

Diagnostics, journals, fingerprints, and digests never contain credentials,
authorization headers, URL user-info/query/fragment, private registry tokens,
or raw unbounded metadata. Canonical Source identity strips those fields before
hashing. Details use an allowlist and length limits; an opaque evidence ref is
used for privileged inspection.

## Safe Acquisition, Inspection, And Extraction

Before runtime implementation is accepted, the owner must prove all of the
following on every supported platform:

- request/redirect/artifact counts, transport/decompressed bytes, entry count,
  directory and closure depth, closure node/edge count, component/total path
  length, per-entry/aggregate expansion, parser and metadata memory, CPU and
  wall-clock time, dependency-solver steps, marker operations, and sparse-file
  allocation are hard limits enforced incrementally while consuming input;
- absolute, root-relative, parent-traversal, empty, dot, drive, UNC, alternate
  data stream, reserved-device, trailing-dot/space, and platform-ambiguous
  names are rejected before filesystem creation;
- duplicate names and names colliding after separator, Unicode, case, or
  platform normalization are rejected globally;
- only regular files and directories are accepted; recognized symlinks,
  junctions/reparse points, devices, sockets, and FIFOs are rejected. No ZIP
  extra field has link-creation authority, so Wheel 1.x source hardlinks that
  arrive as regular byte members remain unrelated in the materialized tree;
- every create/open is root-relative, no-follow, exclusive where required, and
  checked against the pinned owner root; ancestor or entry replacement fails
  closed;
- malformed headers, inconsistent local/central metadata, overlap, truncation,
  unsupported compression/encryption, duplicate records, and trailing payload
  fail closed; and
- rejection closes handles, records evidence, and leaves no selectable
  revision, binding, desired-state change, or attacker-controlled file outside
  quarantine.

Python artifacts are verified wheel-only. The owner verifies filename,
compatible tags, `WHEEL`, `METADATA`, and the complete `RECORD` relation before
canonical-tree publication. Missing, mismatched, duplicate, or unlisted files
are rejected. Metadata is parsed as inert bytes; no module import, entry point,
setup script, build backend, package-manager hook, or adjacent executable is
invoked. Source distributions are unconditionally rejected by PLC9B. A future
contained build service requires a separate contract and may return only a
digest-addressed wheel to this same boundary.

Rejected/cancelled quarantine is owner-local temporary state, not artifact GC.
The versioned quota profile bounds outstanding quarantine count, aggregate
bytes, and maximum age per store. A terminal disposition attempts immediate
rooted cleanup; cleanup failure records
`package_quarantine_cleanup_retryable` in retry domain `cleanup`, keeps a
bounded tombstone/status projection, and blocks new admission before exceeding
the store quota. Repair retries only exact owner-root cleanup and never resumes
the terminal Package operation. Evidence journals
retain bounded fingerprints/status, not untrusted bytes; TTL never authorizes
deletion of a committed or pinned immutable revision.
The operation's terminal `rejected`/`cancelled` disposition never reopens; a
separate `cleanup_retryable` substatus records cleanup progress and repair.

## Exact Entrypoint Gate

The canonical source occurrence inventory is maintained in
`plugin-lifecycle-plc9-inventory.md` and verified from the Python AST across all
of `src/loushang`. It has two independent machine-checked blocks:

- an ingress/declaration inventory of 110 exact `(path, qualified scope,
  lifecycle symbol)` rows and 163 occurrences; and
- an effect/capability inventory of 141 exact rows and 157 occurrences covering
  materializer/backend/store/source-resolver/operations construction plus
  materialize/update/remove/forget/publish/bind/reopen capabilities.

Together the inventories include:

- Coding and shared CLI queries/commands;
- RPC Package capabilities and bindings;
- Session public ports, facade forwarding, and lifecycle adaptation;
- `SessionPackageController` and `PackageOperationsRuntime` composition;
- startup `PackageSourceResolver` auto-materialization; and
- direct `PackageMaterializer` sync/check and mutable remove/forget seams.

The scanner counts module/class/function definitions, imports and renamed
imports, names, attribute access, and exact dynamic strings at the narrowest
scope. Adding, deleting, renaming, or changing a count requires the same
reviewed inventory update. Computed reflection, string-built method names, and
callable laundering are forbidden, not “unseen means allowed.” Static inventory
does not claim a complete Python call graph: runtime route-conformance and
negative side-effect tests remain an activation gate.

During implementation every entrypoint submits the unclassified typed request
to the one ingress authority before side effects. Only independently proved
`non_plugin` input may reach separately accepted behavior. `plugin_bound` or
`indeterminate` enters the PLC9B owner or returns the stable classified refusal.
It cannot fall through to the current `uv`/`pip`, Git checkout publication,
direct mutable removal, or startup auto-materialization path. Transport modules
may import only the future application port/records; the concrete materializer,
backend, store, classifier, ledger, and quarantine owner remain forbidden.

## Epoch, Upgrade, And Downgrade Fence

The first B epoch is an offline, fail-closed cutover rather than a record that
an already-running pre-fence writer could ignore. The coordinator exclusively
holds the existing common coordination lock, proves all legacy leases and
process registrations quiescent, snapshots the complete pre-B state, creates a
fresh identity-pinned B-epoch namespace unreachable through old writable root
names, writes the minimum-runtime fence, and atomically switches the Product
root pointer. Only then may the first B transaction start. The legacy namespace
becomes read-only replay/restore input. If quiescence, exclusive ownership,
snapshot durability, or atomic pointer replacement cannot be proved, cutover
aborts without changing either root. Supervisors also refuse to start a
pre-fence binary against the new root.

This establishes the Package lifecycle epoch and minimum fence-aware runtime
against the exact new root identity before any B transaction or staged object.

Every fence-aware process checks the epoch record and exact Package-store root
identity before Source, lockfile, binding, revision, or quarantine access. A
newer epoch, an active different-epoch lease, or unknown evidence yields
`package_runtime_epoch_unsupported`; mixed-epoch writers are never admitted.

A pre-fence binary cannot be made safe by a record it does not understand.
Direct downgrade after any B epoch state exists is unsupported. The only
pre-fence recovery is an offline restore of the complete pre-B Package store,
Source configuration, lock/binding history, desired-state backup, and fence
record, including the exact legacy root pointer, followed by exclusive
old-runtime startup. Restore writes no B-epoch Package, handoff, cleanup, or
epoch journal; optional operator audit lives outside both restored and B store
namespaces. Native fixtures prove the restored snapshot byte-for-byte, that the
B namespace/fence are unreachable from the restored root and old runtime, and
successful exclusive old-runtime startup. Otherwise operators
upgrade to the minimum fence-aware runtime and roll forward. Crash recovery by an older
fence-aware epoch also refuses before touching paths.

Existing lockfiles, bindings, closure-v1 records, and published revisions remain
replay/retention evidence but are `legacy_unverified`. Existing binding/history
is a one-way input that may classify a request as `plugin_bound`; it cannot
prove `non_plugin` and cannot satisfy B recursive closure, commit admission, or
dependency pinning. Existing desired/Instance/binding state is never silently
deleted, rebound, enabled, disabled, or claimed as B-verified.

Adoption requires authenticated reacquisition and the complete B transaction
under a new operation. Successful adoption publishes evidence but does not
implicitly change desired, Instance, binding, or enablement state. Crash/retry
uses the same operation fingerprint and receipt. If reacquisition is
unavailable, all legacy state remains byte-for-byte authoritative and visible;
the attempt refuses without implicit rebind/enable. A future explicit operator
trust-import contract would require separate review; PLC9B.0 does not invent
one. Upgrade -> downgrade refusal -> roll-forward, native initial cutover with
live pre-fence-writer refusal, authenticated adoption, unavailable
reacquisition, adoption crash/retry, old-state, and exclusive offline-restore
fixtures are mandatory manifest cases.

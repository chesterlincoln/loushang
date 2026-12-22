# Loushang Hosting H6 Managed Launch Preparation

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/managed-launch-preparation-h6.md)

## Purpose

H6 closes the mechanical gap between the implemented Hosting child-session
owner and a caller that requires path-stable executable, cwd, inherited
resource, and containment launch mechanics. It does so without transferring
Policy, Approval, Authorization, Sandbox policy, Product activation, or Worker
meaning into Hosting.

This document fixes responsibility and proof obligations. It deliberately does
not reserve Python class names or claim that the current Linux-only Harness
sealed-descriptor implementation is a cross-platform contract.

## First-Principles Decisions

1. **Meaning stays with the caller; mechanism stays with Hosting.** The caller
   decides whether a launch is admitted and which constraints are mandatory.
   Hosting owns only the OS resources and operations needed to realize an exact
   admitted specification.
2. **An opaque lease crosses the ownership boundary.** Raw descriptors,
   handles, process objects, mutable paths, spawners, and backend instances are
   never public contract fields.
3. **Preparation is request-bound and one-use.** The lease is bound to the
   complete normalized launch request, preparation-specification fingerprint,
   selected backend identity, and one fresh attempt identity. It cannot be
   replayed, retargeted, copied to another host, or reused after any spawn
   attempt.
4. **Final verification is adjacent to the effect.** Identity and required
   native properties are rechecked after endpoint creation and immediately
   before the sole OS spawn operation. Failure closes every acquired resource
   before it is reported.
5. **Required means fail closed.** Unsupported capture, containment, handle
   transfer, or tree ownership never falls back to a mutable path, ambient
   inheritance, stdio rendezvous, TCP, or a weaker backend.
6. **Evidence does not acquire authority.** Hosting may report bounded facts
   such as material acquired, verified, consumed, or closed. Only the caller
   may interpret its own receipts as Approval, Authorization, Sandbox, Worker,
   or Product evidence.
7. **The five-component model remains stable until discovery disproves it.**
   Contract Model owns neutral shapes; Platform Adapter Set owns native
   acquisition/transfer; Process and Session owners consume the material.
   H6 does not create a generic Sandbox or sixth peer component by naming a new
   capability.
8. **One spawn has one inheritance manifest.** Endpoint resources and opaque
   preparation resources are combined inside Hosting into one private exact
   allowlist. Duplicate slots, descriptor/handle aliasing, stdio collision, an
   already-consumed resource, or any ambient extra fails before OS creation.
9. **Identity covers the execution closure.** Freezing only the final payload
   is insufficient when a containment launcher, script interpreter, runtime
   loader, or platform image dependency can be substituted. Every supported
   preparation profile names the exact execution-closure identities it proves;
   unknown or unproved chains fail closed.
10. **Capture is reservation-scoped and bounded.** The receiving Process/Child
    Session Host mints capture authority only for one already-reserved start
    transaction. The capability has the same backend identity and fixed
    resource limits, expires with that transaction, and cannot preallocate an
    unbounded pool beside host capacity.
11. **Acquisition attaches before cancellation can land.** A capture backend
    synchronously attaches every acquired native resource to the receiving
    reservation before its first post-acquisition cancellation point. The
    caller receives only an opaque binding token; it never temporarily owns the
    executable, cwd, token, profile, or inheritance material. If the caller
    raises or is cancelled after capture but before returning its preparation
    lease, the reservation already has everything required for rollback.

## Responsibility Boundary

| Concern | Primary owner | Collaborator | Explicit non-owner |
| --- | --- | --- | --- |
| Product/Plugin selection and rollout | Product/Harness composition | domain adapter | Hosting |
| Policy, Approval, and Authorization | Harness authority owners | Product policy | Hosting |
| required-containment selection and semantic evidence | Harness Sandbox owner | Product policy | Hosting |
| neutral preparation specification and lease vocabulary | `HOST-CMP-CONTRACT` | trusted consumer | Product catalog |
| native executable/cwd/resource acquisition and identity recheck | `HOST-CMP-PLATFORM` | Process Host | Harness Worker |
| exact spawn and process-tree ownership | `HOST-CMP-PROCESS` | Platform Adapter | Sandbox policy |
| preparation + endpoint + process transaction | `HOST-CMP-SESSION` | Process/Endpoint hosts | domain generation owner |
| Worker handshake, recovery, and restart | Harness Worker supervisor | Product/domain adapter | Hosting |
| Capability generation publication and retirement | exact Harness/domain owner | Worker adapter | Hosting |

The Sandbox owner may issue a signed or capability-bound requirement/receipt
to trusted composition, but Hosting neither verifies its business meaning nor
publishes it. Conversely, the Sandbox owner does not retain or transfer raw
native launch resources after Hosting accepts ownership.

## Two-Sided Preparation Boundary

The accepted H0--H5 `LaunchPreparationPort` remains caller-owned: it chooses
the exact wrapper/containment request, validates the caller's receipts, and
owns semantic cleanup. H6 adds only a complementary Hosting-owned one-shot
capture capability to trusted composition for the already-reserved start
transaction. The caller may request capture of admitted executable/cwd
identities and refer to those resources through typed opaque binding slots; it
cannot read their descriptor/handle values or hand them to a different
spawner.

The resulting preparation lease therefore joins two owners without blending
their meaning:

- the caller half owns the rewritten exact request, authority revalidation,
  containment-plan meaning, and caller cleanup; and
- the Hosting half owns native resource acquisition, private spawn binding,
  one-use consumption, and native cleanup.

Until `prepare_managed` returns a result, any caller semantic candidate remains
caller-owned. A managed preparation adapter that raises or is cancelled after
capture must close that candidate through its own cancellation-safe owner
operation; Hosting simultaneously rolls back every native material already
attached to the reservation. Once the result returns and its binding is
consumed, the joined preparation lease owns both cleanup paths.

H6.1 must select and prove one common composition protocol. Candidate shapes
include typed opaque binding slots or private double-dispatch into the selected
backend. String placeholder substitution, duck-typed raw-handle carriers, and
backend option dictionaries are forbidden. H6.1 begins with non-committing
POSIX and Windows feasibility probes. Those probes validate that one private
core can represent attachment, verification, claim, transfer, and close on both
platform families; they are inputs to, not implementations of, H6.2 or H6.3.
Only after both probes succeed does the fake-backed H6.1 freeze the common core.
H6.2 and H6.3 may add reviewed platform-private profile data without changing
that ownership state machine or public H0--H5 contracts. H6.0 reserves no
public fields or symbols.

The capture capability is a leaf resource operation. It must not reserve
Process/Child Session capacity, call either host recursively, select a backend
independently from the receiving host, or publish a lease. This prevents the
caller-owned preparation callback from re-entering the transaction owner and
creating a lock, capacity, or backend-identity cycle.

Opaque here is an API and ownership property, not a hostile same-process Python
security boundary. Only trusted composition and its preparation adapter receive
the object; an untrusted Plugin or Worker process never does. Sandbox/process
isolation remains the security boundary for untrusted code.

## Opaque Capture State And Resource Transfer

Each capture authority and captured material has one serialized owner
operation. The normative state machine is:

```text
MINTED -> CAPTURING -> CAPTURED -> VERIFYING -> VERIFIED
                                            -> CLAIMED -> ATTACHED -> CLOSED
any pre-ATTACHED failure -------------------------------> CLOSED
ambiguous spawn/transfer -------------------------------> FENCED
```

- `MINTED` is bound to one reservation, attempt, and backend. Capture is legal
  once; a second or concurrent call fails before acquisition.
- The backend invokes the reservation attachment callback synchronously while
  `CAPTURING`, before returning material or reaching a cancellation point.
- Verification and claim are one-use operations bound to the complete prepared
  request. Concurrent verify, claim, replay, retarget, or close joins or loses
  against the single owner operation; it never performs a second native action.
- `CLAIMED` through process attachment is an uninterruptible backend critical
  section containing the unique inheritance-manifest claim, sole OS process
  creation effect, and synchronous process attachment callback. Caller
  cancellation is observed only after its outcome is known and cleanup is
  owned. The attempt mints the only valid pre-effect `not-created` receipt; the
  matched backend crosses its effect gate immediately before OS creation. A
  trusted native backend may then mint a distinct settled-without-process
  receipt only when the operating-system attempt conclusively returned with no
  owned process. Neither receipt is valid after an attachment witness. An
  unreceipted or unknowable post-effect outcome becomes `FENCED`, never a retry
  authority.
- A close racing with capture/verify/claim waits for that owner operation. It
  must not close a descriptor or handle whose transfer outcome is unresolved.
  Repeated close joins one idempotent cleanup operation.

Resource classes have explicit successful release points:

| Resource class | Parent-side owner before spawn | Successful handoff/release |
| --- | --- | --- |
| executable, cwd, launcher/interpreter and loader identity references | reservation-scoped captured material | close parent copies only after the backend confirms the OS consumed or duplicated the exact reference |
| child-inherited descriptors/handles | one combined inheritance manifest | transfer only the exact allowlist; close parent child-side copies immediately after confirmed attachment |
| token, AppContainer/profile, namespace, Job, or equivalent process-lifetime containment resource | captured material, then attached Process Lease | retain until the complete process tree exits and platform cleanup settles |
| caller semantic preparation lease | caller preparation owner, then Process Lease | close after attached process finalization; close during rollback if publication never occurs |
| opaque binding token | caller-visible but non-owning | expires when the reservation leaves `CAPTURED` or the transaction closes |

No successful path leaves native material owned only by a callback-local
variable. A capture acquisition failure that cannot close all attached
material faults and retains the reservation as cleanup debt. A joined native
plus caller preparation is likewise attached to the Child Session reservation
before endpoint acquisition and remains there until Process Host accepts it.
Lower Process/Endpoint cleanup debt is retained by exact session and source;
an unrelated `CLEANUP_FAILED` exception is never treated as proof that a lower
owner still holds resources.

## Accepted Contract Properties

The private H6.1 schema expresses only the minimum neutral constraints that
Hosting can enforce mechanically:

- normalized expected launch-request fingerprint;
- executable content and file identity expectations, without a caller-visible
  native descriptor/handle;
- cwd directory identity and access intent, without granting a writable cwd by
  implication;
- a closed execution-closure profile covering the containment launcher,
  payload, and any interpreter/loader identities required by that profile;
- a closed loader/search policy covering environment keys, search roots, and
  dependency content identities that can affect executed code;
- an exact required native preparation profile selected by trusted
  composition, not by environment fallback;
- the finite inherited-resource intent already admitted by the endpoint and
  stream contract;
- bounded attempt/correlation identities suitable for observations; and
- an idempotent close path for every resource acquired before spawn.

Every profile must either bind each dynamic dependency to a content identity or
bind it to an immutable, explicitly admitted platform-image trust root. It
normalizes or rejects loader-affecting environment such as `LD_*`, `DYLD_*`,
DLL search controls, `PATH`, `PYTHONPATH`, and language/runtime preload paths.
Scripts or dynamically linked programs whose effective closure cannot be
proved fail closed rather than silently reducing "execution closure" to the
top-level executable.

The contract must not carry Product IDs, Plugin declarations, Approval records,
credentials, arbitrary environment discovery, raw containment commands, raw
platform handles, or an extensible dictionary of backend options. A
platform-specific private representation may be richer, but remains behind the
selected Hosting backend.

The existing caller-provided `LaunchPreparationPort` remains the semantic
fence. H6.1 adds a separate private managed-preparation port and reservation
capture capability while preserving H0--H5 compatibility. Native H6.2/H6.3
profile data remains private behind matched backend double-dispatch; promotion
of any author-facing field is a separate versioned contract decision.

## Successful Interaction

```text
Product/Harness composition
  -> select exact Product/contribution and obtain authority receipts
  -> Sandbox owner: build the admitted exact containment plan
  -> Child Session Host: start(exact request, preparation port)
  -> preparation port: validate caller meaning and invoke Hosting capture port
  -> Hosting Platform Adapter: acquire opaque executable/cwd/binding material
  -> preparation port: return exact rewritten request + joined opaque lease
  -> Inherited Endpoint Host: acquire the one child endpoint
  -> preparation lease: final request, identity, and native-property verification
  -> Hosting backend: build one collision-free endpoint + preparation allowlist
  -> Process Host: atomically consume preparation + endpoint inheritance at spawn
  -> Child Session Host: publish process lease + host endpoint
  -> Harness Worker supervisor: handshake and domain admission
  -> Product/domain owner: publish an accepted generation
```

The first publication is a Hosting resource publication. The final publication
is a domain decision and is outside Hosting.

## Failure, Cancellation, And Cleanup

One owner transaction covers every pending resource. On rejection, failure, or
cancellation it attempts all reachable cleanup in this order unless a native
backend proves a stricter order is required:

1. prevent Child Session publication and mark the opaque preparation consumed;
2. terminate, kill, and reap an attached process tree if spawn crossed the OS
   creation boundary;
3. close the unused child endpoint and host endpoint;
4. close native executable, cwd, token/profile, and containment resources;
5. close the caller preparation lease and release capacity; and
6. propagate the primary typed failure with bounded cleanup context.

Caller cancellation is re-raised only after owned cleanup settles. An uncertain
spawn or cleanup result fences the host/attempt; it never authorizes a retry on
the Current owner within the same attempt.

## Activation Fence

H6 is necessary but not sufficient for PLC9C5. Product/native Worker activation
requires a separate Product-owned change that consumes H6 evidence, binds an
exact domain adapter and generation owner, supplies recovery and rollback
receipts, and passes native cross-entrypoint conformance. The bounded native
operator adoption above is not that general rollout. For the generic route:

- `WorkerHostingActivationV1.owner` remains `"current"` by default;
- a selected Hosting failure never falls back within the same attempt;
- no environment variable, auto-detection, or missing configuration enables
  the Hosting Worker owner; and
- the PLC9C5 Product-activation/platform absence guard remains intact for this
  generic route outside separately accepted native scopes; the precise H5 consumer
  check records the A63 exception.

# Continuity Stable Reference Boundary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/continuity-stable-reference-boundary.md)

## Current Binding Lifetime Ownership (A174)

The public `CodingContinuityComposition` and private failed-construction data
record retain their Coding data fields, constructors and nominal identities.
Their complete methods now inherit the existing Continuity scope's private
`_ContinuityCompositionLifetime` and `_ContinuityBindingReservationLifetime`.
The ordinary bases add no second state or instance dictionary to the original
non-slotted data records. The concrete Hub, Publication, Profile binder/binding,
generation and pending-cleanup objects are the existing Core owners.

`harness.continuity._binding_lifetime.shutdown_bound_continuity` owns the full
bound-slot shutdown, retained reservation retry, original owned Task join and
identity-checked deletion. Coding's entrypoint binds its original slot name,
actual Coding composition/reservation classes and error policy. Unknown or
foreign bindings stay outside that nominal admission. An existing optional
owned-cleanup callback remains at its original final point; it is not claimed
to be pure or newly migrated IO.

The three flag and failure contracts remain separate: Hub/Publication and
binder success precede `_core_shutdown`; owned cleanup success precedes its
completion flag and final shutdown. Reservation cleanup catches each
`BaseException`, records its original code, continues later owners, and clears
only successful references. Caller cancellation removes a binding only if the
owned operation actually succeeded (and reservation codes are empty) and the
slot still holds that exact object. Task-creation rejection behavior is not
changed in this migration. These implementation placements preserve CLA7d's
reference authority and shutdown order; no graph binding, payload format or
storage capability is added.

## Decision Summary

1. **One typed observation reference.** `StableContinuityReference` is the
   only supported way for anything outside the process authority to observe
   continuity. It is a narrow, typed, async port over the hub's existing
   verbs (`query`, `preview`, `prepare`, `delete`) plus one frozen
   issuance-time metadata snapshot, and it revalidates authority liveness on
   every verb call. It owns nothing and cannot dispose anything.
2. **The process authority keeps exclusive ownership.** The concrete
   `ContinuityHub`, the Profile binding, and the binder remain owned by the
   Product runtime composition (`CodingContinuityComposition` today). No
   Session, graph node, CLI flow, or surface stores a `ContinuityHub`.
3. **Explicit shutdown order.** Reference invalidation, outstanding
   activation-lease abort, and in-flight join happen inside the process
   authority before the Profile binding is disposed. Session disposal
   completes before continuity shutdown begins; continuity shutdown must
   still succeed when a Session died without releasing its reference.
4. **Graph `stable_reference` stays fail-closed.** No graph node references
   continuity in this slice. Promoting continuity to a Session-graph
   dependency requires a concrete accepted Session Consumer and a separate
   decision; that Provider would receive a process-issued reference as an
   identity-only binding input and would never construct or own a hub.

## The Stable Continuity Reference

`StableContinuityReference` is harness-owned
(`src/loushang/harness/continuity/`, alongside the hub) and Product-neutral.
It is distinct from `PreparedActivationLease`, which remains an activation
handle with its own existing consumption semantics while the authority is
live.

Issuance and semantics:

- issued only by the process authority through one entrypoint
  (`ContinuityHub.reference()`); construction anywhere else is an
  architecture-gate violation;
- every verb revalidates liveness before delegating; after the authority
  begins closing, calls fail with the typed `StaleContinuityReferenceError`
  and never reach a provider;
- **admit protocol:** each verb performs its liveness check and in-flight
  registration synchronously, with no `await` between check and
  registration, so a verb admitted before close starts is always joined by
  close and a verb arriving after close starts never reaches a provider;
- `release()` is synchronous, idempotent bookkeeping so a Session or surface
  can declare it is done early; a released reference fails subsequent calls
  with the same typed error;
- the reference holds no disposal power over hub, binding, binder, or
  providers; releasing is never a precondition for authority shutdown;
- the reference carries no credentials, callbacks, or Product content; it is
  an identity-bearing observation port only.

### Observation Descriptor

Migrating the existing surfaces requires the hub's composition metadata
(domain filter options and sort options). The reference exposes one
synchronous property, `observation`, returning a frozen issuance-time
snapshot:

```text
ContinuityObservationDescriptor (frozen dataclass)
  experience: ExperienceDescriptor        # identity of the composed experience
  providers: tuple[ContinuityProviderDescriptor, ...]  # identity and admission metadata, no instances
```

The descriptor is identity-only metadata captured at issuance; it has no
liveness semantics, holds no provider object, and remains readable after
close so surfaces can render a stable final frame. It never exposes
credentials, callbacks, or provider instances.

## Shutdown Order Contract

The contract has three ordered steps and one failure rule:

1. **Session scope retires first.** When a Session-scoped holder exists, it
   releases its `StableContinuityReference` during Session shutdown, before
   Session Graph disposal completes. Release is cooperative bookkeeping; the
   authority must not depend on it for correctness.
2. **Authority close.** `CodingContinuityComposition.shutdown()` first awaits
   `ContinuityHub.close()`. Close, in one cancellation-atomic and idempotent
   operation:
   - marks the authority closing, staling every outstanding reference
     immediately (new verbs fail with `StaleContinuityReferenceError`);
   - aborts every issued-but-unconsumed `PreparedActivationLease` using the
     existing idempotent abort semantics, so no activation consumption runs
     after the binding is disposed; and
   - joins in-flight reference-guarded operations exactly once.
3. **Binding disposal.** Only after close completes does shutdown dispose
   the Profile binding via the binder. The binding is never disposed while
   a reference-guarded operation is in flight or an activation lease remains
   consumable.

**Close-then-record restructuring.** The current
`CodingContinuityComposition.shutdown()` sets `_shutdown = True` before
awaiting disposal (mark-then-execute). This slice restructures it: the
composition records shutdown completion only after `ContinuityHub.close()`
and binding disposal both succeed. A failed or cancelled close leaves the
composition unrecorded, so the retry called out below is actually reachable.

Failure rule: continuity shutdown runs even when Session disposal failed
(the existing `try/finally` ordering is part of this contract). Close
therefore force-stales references and aborts activation leases whose holders
died without releasing; unreleased references are stale, not leaks. A failed
close retains the un-disposed binding and surfaces a retryable diagnostic
rather than disposing underneath live operations.

## Explicit Non-Goals

- no graph node, Provider, or Consumer for continuity in this slice;
- no unlock of the graph `stable_reference` requirement binding;
- no hot replacement, refresh, or rebind of continuity packs (the slot
  remains sealed);
- no redesign of `PreparedActivationLease`: while the authority is live,
  activation semantics are unchanged; close only applies the existing
  idempotent abort semantics to outstanding leases;
- no second ContinuityHub, hub registry, or service-locator access; and
- no new Product policy about which continuity providers exist.

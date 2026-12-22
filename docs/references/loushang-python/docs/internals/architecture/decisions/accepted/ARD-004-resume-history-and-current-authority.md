# ARD-004: Separate Resume History From Current Execution Authority

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md)

## Decision Question And Drivers

When a Coding Session is resumed after an installation, composition, resource,
plugin, tool, or policy change, which historical facts must still match the
current process before the Session can be viewed or continued?

The principal drivers are as follows.

1. Old history remains readable after ordinary environment changes.
2. New operations obey current authorization and execution policy.
3. Read-only inspection cannot acquire a Writer, execute third-party code, start
   a Worker, or write Session authority, activation, or Worker journals.
4. Embedded and Hosted use the same compatibility classification after their
   respective Product identity conditions are met.
5. A history preview cannot silently become an executable branch.

Current code couples these questions. `coding/composition_provenance.py` resolves
the stored set against the current registry and compares its fingerprint.
`coding/session_manager.py` compares stored Runtime and Capability Profiles
with current snapshots for persistent restore. `coding/session/agent_session.py`
compares startup receipt fields with the current composition and refuses
historical input without startup evidence. `coding/managed_catalog.py` uses
current-profile validation to classify a candidate as available. Tests in
`tests/coding/test_plugin_p3_composition_choice.py`,
`tests/coding/test_runtime_profile.py`, and `tests/coding/test_cli.py` encode
these current refusals. This is source evidence, not an accepted future
behavior.

## Decision And Exact Scope

Select the third option for ordinary Resume. Historical provenance, receipt,
Runtime Profile, and Capability
Profile are immutable audit facts. Decode them using their own versioned shape
and internal references. Current registry entries or snapshot equality cannot
retroactively invalidate those facts. A missing `codingCompositionSetV1` is
classified as `legacy_unknown`; it is not proof of an invalid Conversation
JSONL v1 file or permission to infer a Product.

The read path separately classifies core data readability, Product identity,
historical composition intent, and current continuation capability. It keeps
core schema and decryption checks, read authorization, identity conflict checks,
and bounded parsing. Unknown extension records remain inert. Where Product
identity is proven and the core format is compatible, an Embedded legacy
Session can retain its ID and original Header. A Hosted Session with canonical
Hosted identity can do likewise. A Product-known file without Hosted canonical
identity is a readable migration candidate, not an automatic Hosted adoption.
An unknown or conflicting Product identity is not guessed from a caller's
`product_id` argument.

Read-only opening uses a read-only store and a bounded projection. It does not
repair a partial JSONL tail, enroll a Session, acquire a Writer, import
third-party or workspace Python, run factories or registration, start a Worker,
or write activation and authority journals. Insufficiently verified pages are
marked preview. Selected-path verification is required before execution.

Continuation is a separate admission under the current Product policy,
permissions, approval, sandbox, and tool gateway. Stored receipts and profiles
cannot grant present authority. Explicit historical intent such as composition
set, model, thinking, cwd, or disabled tools is preserved where satisfiable;
otherwise the Product reports a typed unavailable or rebind reason. A current
permission expansion requires a valid confirmation fact from the owning
approval mechanism. A plan, view, or read-only candidate never implies that
the runtime is activated or that input is committed.

This decision alone does not enable a writable current Resume. Writable
activation requires the separate continuation transaction and Hosted admission
decisions, plus their failure and version evidence. Optional exact historical
replay and implicit Embedded-to-Hosted adoption are outside this decision.

## Consequences And Release Boundary

### Current Embedded Subject Input

The default primary CLI runtime builder now binds its actual original Coding
Root to its actual native Interactive Approval owner once, before Session
creation. Delegated invocation profiles and custom runtimes are not given this
binding. The original Root can observe a bounded subject digest only from its
own current history input scope. The digest refers to that live Root/Approval
object custody and the Product Root actor; it is not an OS privilege claim,
serialized authentication credential, Policy grant or effect receipt.

The Root independently checks this subject before Resume Writer acquisition
and along its original admission path. Exact current Approval confirmation
remains separate. The native confirmation binds the Embedded subject owner
code and the complete attempt, and rechecks the retained original Root and
Approval owner after the transient display scope ends. Root close, Approval
close, owner replacement, another Root, changed subject/actor, and removal of
the subject binding cannot reuse the old confirmation. No new subject ledger,
authority journal or lifecycle owner was introduced.

This supplies the Embedded subject dependency in the default runtime builder;
it does not establish the default history/first-input coordinator, current
content closure, effect settlement or writable Hosted activation. Existing
current Policy, Sandbox and Approval checks remain required. Its producer and
default-builder regressions are in
`tests/coding/test_resume_permission_confirmation.py`; original native model
send/revocation checks use it in `test_runtime_resume_first_input.py`.

Coding owns compatibility and historical intent. Harness owns read-only
projection and Writer fencing. AppHost retains Product identity and one live
binding. AppService observes a narrow Product status and admission port, not
the Coding plan or Harness internals. Clients display typed read, preparing,
pending, and unavailable states without treating a preview as ready.

A read-only compatibility release can precede writable implementation if it
keeps the old writable gate and proves zero authority effects. Deleting the
current equality checks without replacing execution admission is not a valid
implementation of this decision. Read-only compatibility adds no persisted
record format; writer and rollback version policy belongs to the continuation
transaction decision.

# Policy And Approval Redesign

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/policy-approval-redesign.md)

## 1. Decision

Use a product-neutral **authorization runtime** instead of Product-local,
tool-shaped Policy/Approval implementations:

```text
Action proposal
  -> canonical action + requested effects
  -> policy evaluation
  -> allow / deny / require approval
  -> optional approval and scoped grant
  -> execution-time revalidation
  -> constrained execution
  -> audit events
```

The runtime is a composition of focused Harness modules, not a requirement to
place every concern in one package:

```text
loushang.harness.tools             explicit authoring and execution bindings
loushang.harness.policy            decisions, subjects, normalization, traces
loushang.harness.approval          consent lifecycle and bounded grants
loushang.harness.authorization     effective execution-profile intersection
loushang.harness.tools.workspace   live Gateway and common action adapters
```

`Policy` remains the decision mechanism inside this composition. `Approval` is a
separate consent lifecycle. A sandbox or another executor is the enforcement
mechanism. These three concepts must not be collapsed:

| Concern | Question | Owner |
|---|---|---|
| Policy | May this actor attempt this exact action? | authorization runtime |
| Approval | Who may grant a bounded exception, and for how long? | approval coordinator |
| Enforcement | What can the process actually read, write, execute, or reach? | executor/sandbox using the authorized profile |

`PolicyDecision(allow|deny|ask)` intentionally remains a narrow verdict.
Action fingerprints, typed effects, actor provenance, grants, approval
options, and execution profiles are separate immutable values around that
verdict; they are not optional fields accumulated on one decision object.
`ApprovalDecision` distinguishes allow, deny, abort, and scoped retention
metadata for the local/session lifecycle. Timeout, cancellation, and stale
responses are coordinator transitions that resolve to or reject those bounded
decisions. Durable ownership and rehydration will add stores and records
without widening a decision into a runtime container.

## 2. Scope

This architecture governs effectful actions initiated by:

- a user or CLI command;
- a root or child Agent;
- a Product runtime;
- an extension;
- an MCP server or connector;
- a Method/Work executor;
- a daemon.

It covers:

- tool calls and process execution;
- filesystem and workspace effects;
- network access;
- Git publication and workspace integration;
- secret access;
- child-Agent creation and delegated capabilities;
- MCP connection and tool invocation;
- daemon and durable Work control actions;
- Product-specific effects such as export or upload.

It does **not** replace:

- extension activation policy;
- package or resource source trust;
- Product planning policy;
- model selection policy;
- Method scheduling semantics.

Those domains may call the authorization runtime before an effect, but they
retain their own domain models.

## 5. Low-friction Default

The target experience is:

> Normal coding should run dozens of tool calls without approval. Interrupt the
> user only for destructive, publishing, privileged, secret-bearing, or
> externally effectful actions.

This is a hard product requirement, not an optional presentation refinement.
Approval count is a quality metric.

### 5.1 Approve boundary crossings, not command strings

Policy should not ask because an argument changed. It should ask only when the
new action crosses a security boundary.

```text
typed action
  -> capability family
  -> resource scope
  -> gated effects
  -> effective execution containment
  -> allow or require approval
```

The standard Coding profile automatically allows:

| Action | Default |
|---|---|
| read, grep, list, inspect | allow |
| edit/write inside the active workspace | allow |
| formatting, tests, type checks, compilation | allow |
| local Git inspection, staging, commits, safe branch deletion, and recoverable integration | allow |
| cleanup performed internally by admitted build/test tools | allow |
| public network reads without credentials or execution | allow through the network policy |

It requires approval when any of these gates is present:

| Gate | Examples |
|---|---|
| destructive or poorly recoverable | recursive deletion, `git reset --hard`, `git clean -fdx`, overwrite of broad/untracked data |
| publication or external mutation | `git push`, deploy, publish package, send message, upload artifact |
| privilege or system escape | `sudo`, system configuration, writes outside admitted roots |
| secret access | credentials, private keys, protected environment values |
| external code/effect | package install scripts, downloaded code execution, authenticated POST, remote administration |

This is broader and safer than a rule that prompts only for `rm -rf`.
Destructive behavior can also be expressed through Git, redirection, Python,
`find -delete`, `dd`, installer scripts, or Product-specific APIs.

### 5.2 The safe coding capsule

Most automatic permission comes from containment, not from trusting the
command name:

```text
active workspace roots    read/write
declared temporary roots  read/write
repository metadata       bounded local VCS operations
outside roots             read-only or denied
secrets                    absent unless explicitly granted
network                    public read profile or denied
privilege escalation      denied
external publication      denied
```

When enabled and available, the capsule lets an unknown command run without
approval while preventing the five gated effects. It is a defense-in-depth
mechanism and a way to reduce approval frequency; it is not a prerequisite for
ordinary Coding in the default profile. The default configuration does not
enable an OS sandbox.

If the platform sandbox is unavailable, `standard` mode falls back to typed
action classification and the Product risk rules:

- recognized routine local coding remains automatically allowed;
- detected gated effects still require approval;
- ambiguous actions may require approval, but the session does not fail merely
  because an OS sandbox backend is absent.

The Coding adapter may additionally use Git/checkpoint recovery to make broad
workspace changes reversible. Recovery reduces unnecessary prompts, but it
does not authorize publication, privilege escalation, secret access, or
effects outside the checkpoint.

### 5.3 Capability grants, not full argument grants

“Allow for this session” stores a typed matcher. It does not normally store
the complete argument vector.

For example:

```text
uv run pytest tests/a.py -q
```

may propose:

```text
capability: process.run_tests
runner: uv
test_runner: pytest
workspace: <current workspace>
scope: session
```

The grant also covers `pytest tests/b.py`, but it does not cover `uv publish`
or a process outside the workspace.

Security-relevant arguments remain part of the matcher:

| Action family | Parameters retained in the grant |
|---|---|
| tests/format/lint | runner identity, workspace, containment profile |
| Git read/local operations | repository and allowed subcommand family |
| Git publish | remote, repository, ref scope, force policy |
| network | scheme, host, port, method, credential and upload policy |
| filesystem deletion | canonical targets, breadth, recoverability |
| MCP | server identity, tool identity, schema version |

If the adapter cannot safely generalize an action, it offers only “allow
once”. Raw model-authored prefixes are never persisted directly.

### 5.4 Policy-generated approval choices

The common surface renders the exact options carried by the Policy result. A
typical bounded publication prompt may show:

1. **Allow once**
2. **Allow this capability for the session**
3. **Always allow this typed capability for this project**
4. **Deny and let the Agent continue**

This is not a fixed four-item menu. A destructive action normally offers only
allow-once and deny; a safely generalized repository action may add session
and project choices; a Product may select user scope instead. Escape is not
another spelling of deny: it resolves the pending request as `abort` and stops
the active turn. `/permissions` lists and revokes session, project, and user
permissions.

`once` and `session` are Approval scopes. “Always allow” is a separate
persistent Policy amendment, stored as a typed capability/resource matcher.
It is never represented as `ApprovalScope("always")` and never persists a raw
model-authored command prefix.

The approval summary leads with the crossed boundary:

```text
Publish commits to origin/main
External effect: updates a shared remote branch
```

The full canonical command remains available in details but is not the
permission identity shown as “always allow”.

### 5.5 Fallback for unclassified commands

```text
known safe semantic adapter
  -> execute within its profile

unknown action + all gated effects enforceably blocked
  -> execute in the restricted capsule

unknown action + detected gated effect
  -> require approval

unknown action + no detected gated effect + standard mode
  -> allow with audit, using the best available containment

incomplete semantic classification in standard mode
  -> allow or require approval according to detected effects

invalid action schema or canonicalization
  -> deny

unavailable enforcement when the deployment explicitly requires a sandbox
  -> deny
```

This avoids approval fatigue in the default experience while retaining a
fail-closed enforcement setting for deployments that explicitly require it.

### 5.6 Measurable acceptance target

The Coding playback suite must include representative sessions containing:

- code inspection;
- several edits;
- formatter, tests, and type checks;
- local Git inspection and commit preparation;
- one destructive action;
- one publish action.

For the standard profile:

- routine local coding should generate zero approval requests;
- destructive and publish actions should each generate exactly one request;
- changing non-security test arguments should not invalidate the session
  capability grant;
- changing a remote, target root, credential mode, or effect class must
  invalidate it.

Telemetry and diagnostics should report approvals per 100 tool calls, grouped
by action family and matched rule, without storing secrets or full sensitive
arguments.

## 6. Security Invariants

The implementation must enforce these invariants:

1. **Every effectful execution has one canonical action snapshot.**
2. **Hard and managed denies cannot be overridden by approval.**
3. **A child cannot gain more authority than its delegated envelope.**
4. **A grant is bounded by actor, action matcher, resource scope, lifetime, and
   issuing authority.**
5. **The action executed must match the action approved.**
6. **A pending approval has at most one accepted terminal resolution.**
7. **A stale, duplicate, unauthenticated, or mismatched resolution has no
   effect.**
8. **Non-interactive execution never waits forever for a presenter.**
9. **Policy or adapter failure cannot become an implicit allow.**
10. **Audit data is sufficient to explain the decision without leaking
    secrets.**
11. **Approval is not a substitute for an executor sandbox.**
12. **Persistent grants can only be created from prevalidated proposals, never
    from arbitrary model-authored rule text.**

## 7. Core Domain Model

The examples below define the durable target shape, not current public Python
syntax. The local/session implementation uses `PreparedToolAction`,
`AuthorizedToolAction`, `ToolPolicySubject`, `PolicyDecision`,
`ApprovalRequest`, `ApprovalDecision`, and `EffectiveExecutionProfile`.
Names such as `ActorRef`, `ActionRequest`, `PolicyVerdict`, and the durable
stores below remain design vocabulary until Work/daemon provides their second
runtime consumer.

### 7.0 Terminology Conventions

The implemented policy/approval cluster reuses a small set of words for
distinct concepts. Documentation, docstrings, and new code must use the
qualified terms below; the bare words "rule", "permission", and "grant" are
ambiguous and should not appear without their qualifier.

| Qualified term | Meaning | Implemented type(s) | Not to be confused with |
| --- | --- | --- | --- |
| **policy rule** | Evaluation input: matches a subject and yields allow/deny/ask | `PolicyRule` (`loushang.harness.policy.evaluators`) | retained approval rule |
| **retained approval rule** | Persisted rule created when a user chooses "always allow" during approval | `ApprovalPolicyRule` (`loushang.harness.approval.rules`) | policy rule |
| **permission profile** | Product-selected authority ceiling for a session (e.g. Standard/Cautious/Full Access) | `PermissionProfile` (`loushang.harness.permissions`) | effective execution profile; approval permissions snapshot |
| **effective execution profile** | Frozen, non-widening authority for one execution attempt | `EffectiveExecutionProfile` (`loushang.harness.authorization`) | permission profile |
| **approval permissions snapshot** | Read model of pending requests, session grants, and retained rules | `ApprovalPermissionsSnapshot` (`loushang.harness.approval.grants`) | permission profile |
| **grant proposal** | Proposed, not yet issued session-scoped authority attached to a request | `ApprovalGrantProposal` (`loushang.harness.approval.requests`) | grant |
| **grant** | Issued session-scoped authority stored for preauthorization | `ApprovalGrant` (`loushang.harness.approval.grants`) | grant proposal |

Public type renames to align the type names with these terms are deliberately
deferred: the implemented contracts are the compatibility baseline, and any
rename must follow the deprecation policy once a second Product consumer
revises the contracts.

### 7.1 Actor

```python
ActorKind = Literal[
    "user",
    "root_agent",
    "child_agent",
    "product",
    "extension",
    "mcp_peer",
    "work",
    "daemon",
]

@dataclass(frozen=True)
class ActorRef:
    kind: ActorKind
    actor_id: str
    product_id: str
    session_id: str | None
    parent_actor_id: str | None = None
    work_run_id: str | None = None
```

Actor identity is explicit. A tool call no longer implies that the root Agent
is the caller.

### 7.2 Action

```python
@dataclass(frozen=True)
class ActionRequest:
    action_id: str
    revision: int
    actor: ActorRef
    kind: ActionKind
    parameters: JsonObject
    resources: tuple[ResourceClaim, ...]
    effects: EffectSet
    context: ExecutionContext
    origin: ActionOrigin
    fingerprint: str
```

`action_id` identifies the logical proposal. `revision` increments whenever a
security-relevant input changes. Each actual run also receives a distinct
execution-attempt ID in the event stream. An allow-once grant binds to one
action revision and is consumed by one execution attempt; retries do not
silently reuse it.

`ActionKind` is extensible but namespaced:

```text
tool.call
process.exec
filesystem.read
filesystem.write
filesystem.delete
network.connect
secret.read
workspace.create
workspace.integrate
vcs.publish
agent.spawn
mcp.connect
mcp.invoke
daemon.control
product.export
```

An action adapter must:

- validate and freeze parameters;
- resolve paths relative to the actual execution directory;
- identify resources and effects;
- redact secret-bearing values for presentation and events;
- produce a deterministic fingerprint over the executable snapshot.

The fingerprint covers security-relevant values such as:

- actor and delegation envelope;
- action kind;
- executable/arguments/stdin;
- resolved cwd and paths;
- relevant environment names and non-secret values;
- network host/port/protocol;
- MCP server identity, tool name, and schema/version;
- workspace and branch identity;
- requested permission delta.

### 7.3 Resource claims and effects

```python
@dataclass(frozen=True)
class ResourceClaim:
    kind: Literal[
        "path", "network_host", "secret", "workspace",
        "repository", "mcp_server", "agent_tree", "product_resource"
    ]
    identifier: str
    access: tuple[str, ...]

@dataclass(frozen=True)
class EffectSet:
    filesystem: frozenset[str]
    process: frozenset[str]
    network: frozenset[str]
    vcs: frozenset[str]
    external: frozenset[str]
    orchestration: frozenset[str]
```

Tool-specific semantic adapters are preferred over universal substring rules.
For example, Coding's Bash adapter may parse command prefixes and pipelines,
while a PPT adapter describes an external asset upload without pretending it
is a shell command.

### 7.4 Permission profile

```python
@dataclass(frozen=True)
class PermissionProfile:
    filesystem: FilesystemPermissions
    process: ProcessPermissions
    network: NetworkPermissions
    secrets: SecretPermissions
    tools: ToolPermissions
    workspace: WorkspacePermissions
    agents: AgentPermissions
    mcp: McpPermissions
```

This profile is the maximum effective authority passed to execution. Policy
may narrow it. Approval may select a grant within the applicable ceiling. No
decision may widen it beyond managed, Product, parent-delegated, or executor
constraints.

Implementation checkpoint (2026-07-27): the first enforcement-facing slice is
implemented as `harness.authorization.EffectiveExecutionProfile`. It carries
the currently enforceable filesystem roots and network authority, intersects a
requested profile with its ceiling, adapts current Policy/Approval decisions,
and projects into `SandboxScopeRequest`. Secret filtering, privilege and
external-effect permissions remain in the authorization delivery batches; they
must not be claimed as sandbox enforcement before their gateways migrate.

### 7.5 Policy verdict

```python
PolicyDisposition = Literal["allow", "deny", "require_approval"]

@dataclass(frozen=True)
class PolicyVerdict:
    disposition: PolicyDisposition
    code: str
    reason: str
    risk: RiskLevel
    trace: PolicyTrace
    effective_permissions: PermissionProfile
    obligations: tuple[PolicyObligation, ...]
    approval_plan: ApprovalPlan | None = None
```

`PolicyTrace` records evaluated sources and matched rule IDs. `obligations`
represent required behavior such as audit, sandboxing, redaction, rate limits,
or an explicit user reviewer.

The old ambiguous `ask` name is replaced by `require_approval`: it is a policy
verdict, not an instruction to a particular UI.

## 8. Policy Model

### 8.1 Constraints and decision rules are different

A simple “last rule wins” order is unsafe. The runtime uses two phases:

1. **Compute the authority ceiling**
   - hard Harness invariants;
   - managed/organization constraints;
   - Product constraints;
   - executor/sandbox capabilities;
   - parent-to-child delegation.
2. **Choose behavior inside the ceiling**
   - explicit denies;
   - existing grants;
   - user/project/session rules;
   - mode fallback.

An allow rule can choose behavior only inside the ceiling. It cannot erase a
deny in the ceiling.

### 8.2 Policy sources

```text
hard Harness invariant        immutable
managed policy                organization-controlled, read-only locally
Product policy profile        Product-owned semantic constraints
user policy                   user-owned durable preferences
trusted project policy        repository-local, trust-gated
session policy and grants     ephemeral
action grant                  one-shot
```

For competing behavioral rules at the same legal authority:

```text
deny > require_approval > allow
```

A user may always narrow authority. Project content cannot silently grant
itself more authority. An extension contributes rules only within the
extension's registered trust and capability envelope.

### 8.3 Modes

Modes select fallback behavior; they do not override constraints:

| Mode | Default behavior |
|---|---|
| `standard` | allow routine local coding and actions without detected gated effects; require approval for broader effects |
| `plan` | allow bounded reads; deny mutations and publication |
| `accept_workspace_edits` | allow bounded workspace edits; still gate shell, network, secrets, and publication |
| `non_interactive` | convert unresolved approval requirements to deny unless a valid grant exists |
| `unrestricted` | allow up to the configured ceiling; hard invariants remain |

Products may choose a default mode and presentation labels, but the meanings
above are common.

Sandbox configuration is orthogonal to these modes. With no configuration, the
OS sandbox is disabled and `standard` relies on semantic Policy. When sandboxing
is explicitly enabled, `sandbox_requirement=best_effort|required` is separate
and defaults to `best_effort`; unavailable best-effort enforcement degrades
gracefully to semantic Policy. A managed deployment may select `required` and
fail startup or execution when no backend is available. Enabling the Phase A-C
sandbox alone retains host networking so routine `git`, `gh`, `curl`, and
dependency discovery keep working. The future effective permission profile,
not the sandbox enable switch, narrows individual actions to public-read,
restricted, or denied network access.

### 8.4 Evaluation failures

Each policy contribution declares whether failure means:

- `deny`;
- `require_approval`;
- `abstain`.

Only a trusted, non-mandatory advisory source may abstain. Managed, Product
constraint, canonicalization, and action-adapter failures fail closed. There is
no generic exception path that defaults to allow.

## 9. Grants

Approval produces a resolution and may create a grant:

```python
GrantScope = Literal[
    "action",
    "turn",
    "session",
    "work_run",
    "workspace",
    "project",
    "user",
]

@dataclass(frozen=True)
class AuthorizationGrant:
    grant_id: str
    subject: ActorMatcher
    action: ActionMatcher
    resources: tuple[ResourceConstraint, ...]
    permissions: PermissionProfile
    scope: GrantScope
    issued_by: ReviewerRef
    issued_at: datetime
    expires_at: datetime | None
    source_request_id: str
    revocable: bool = True
```

### 9.1 Grant proposals

An approval screen may offer:

- allow this exact action once;
- allow this safe matcher for the session;
- add a validated user/project rule;
- deny;
- deny with feedback;
- abort the owning turn or run.

These options are generated by policy and action adapters. The model cannot
invent a persistence destination or an unbounded matcher.

Examples:

- process: allow the exact canonical command once;
- process: allow a validated executable prefix in this workspace for the
  session;
- network: allow one exact host for the session;
- filesystem: allow writes below one canonical workspace root;
- MCP: allow one server/tool/schema tuple;
- child Agent: allow one admitted Agent type below the current parent.

Persistent proposals require a stricter validator than session grants.

## 10. Approval Lifecycle

### 10.1 Request and resolution

```python
@dataclass(frozen=True)
class ApprovalRequest:
    request_id: str
    action: ActionSnapshot
    policy_verdict: PolicyVerdictRef
    available_options: tuple[ApprovalOption, ...]
    presentation: ApprovalPresentation
    created_at: datetime
    expires_at: datetime | None
    revision: int

ApprovalOutcome = Literal[
    "allow_once",
    "allow_with_grant",
    "deny",
    "abort",
    "expired",
    "cancelled",
    "superseded",
]

@dataclass(frozen=True)
class ApprovalResolution:
    request_id: str
    expected_revision: int
    action_fingerprint: str
    outcome: ApprovalOutcome
    selected_option_id: str | None
    reviewer: ReviewerRef
    feedback: str | None
    resolved_at: datetime
```

### 10.2 State machine

```text
proposed
   |
   v
pending -------------------------------+
   |                                   |
   +-> allowed_once                    |
   +-> allowed_with_grant              |
   +-> denied                          | terminal
   +-> aborted                         |
   +-> expired                         |
   +-> cancelled                       |
   +-> superseded ---------------------+
```

Only `pending` accepts a resolution. The coordinator compares request ID,
revision, action fingerprint, reviewer authority, and option ID in one atomic
complete-once operation.

### 10.3 Review channels

The coordinator may expose the same pending request to:

- local TUI;
- CLI/RPC client;
- an authenticated daemon client;
- a policy hook;
- a bounded automated reviewer.

The first valid terminal resolution wins. Later responses are recorded as
stale and ignored. A hook or automated reviewer can decide only within its
configured ceiling; high-risk actions may require a user reviewer.

### 10.4 Presentation is a projection

Closing the TUI surface does not mutate authorization state unless the user
explicitly selects deny or abort. In the implemented session baseline,
detaching a presenter leaves the request in the live coordinator. A future
Work/daemon owner may persist that request until expiry or another
policy-defined terminal transition.

The presentation model includes:

- actor and parent/child provenance;
- human-readable action summary;
- typed resource/effect summary;
- risk and matched policy reason;
- exact available options;
- expiry and persistence destination;
- redacted technical details.

### 10.5 Ownership and shutdown

Every request has one continuity owner:

- `session`: cancellation or replacement of that session cancels pending
  requests and revokes its session grants;
- `work_run`: TUI/session detachment does not cancel it; the Work lifecycle
  resolves cancellation and restart;
- `daemon`: the daemon store owns expiry and reattachment;
- `action`: the request ends with the one execution attempt.

Closing a child Agent cancels its session-owned pending requests. Closing the
root session recursively cancels session-owned child requests, but it does not
delete a request already transferred to a durable Work owner. Persistence is
therefore an explicit ownership transfer, not an accidental consequence of
writing a request to disk.

### 10.6 Exact action confirmation across awaits

`InteractiveApprovalResolver.confirm(request)` provides an ephemeral
`ApprovalConfirmation` for a coordinated Product action. It can reuse a
currently matching native session grant or retained Policy rule. Without such
a fact, issuance requires an accepted interactive `handle_result` response;
a plain allow decision from headless fallback does not issue confirmation.
Ordinary `resolve` and Tool authorization retain their existing behavior.

`require_current_confirmation(confirmation, request=...)` validates the
issuing resolver's object identity, the exact frozen request and its current
grant/rule, when applicable. Copying fields or replaying a serialized value
does not create authority. `allow_once` confirmation remains local to that
exact coordinated action; it does not become a Tool grant or a reusable
capability matcher. Products continue to check current actor, Policy and
execution ceiling separately at each effect boundary.

The resolver admits at most sixty-four outstanding confirmation actions.
`release_confirmation` releases or revokes a delivered fact. Actor cancellation
and actor grant revocation invalidate that actor's delivered facts. Session
close/dispose invalidates all confirmation facts, including when the same
resolver is reopened. Existing session-grant retention across presentation
close remains unchanged. Cancelled/denied waiters leave no confirmation fact.
Coalesced requests can reuse an accepted session grant; an `allow_once`
response for one action does not confirm another action.

Coding's Resume permission request binds the exact target Session/leaf,
ancestry, Plan, subject, candidate epoch and owner-observed permission expansion
to this original owner. This confirmation prerequisite does not compute live
Policy, settle activation effects or make Resume ready by itself.

Resume may additionally bind a native `EffectiveExecutionProfile` to its exact
confirmation request. The Authorization owner's
`execution_profile_expansion_codes` compares readable/writable roots, denied
subtrees and network rank. Missing baseline is explicitly unknown. Comparison
is bounded to 64 roots per field and is data only: a historical baseline or an
empty difference does not prove a live subject, Policy or approval.

Coding's native Approval request carries reviewable current scope data and a
fingerprint bounded to 16 KiB, alongside bounded expansion codes. Revalidation
requires an explicitly supplied current scope matching the confirmed scope,
then checks the same original resolver's confirmation. Omitting or changing
that scope cannot borrow the fact. Current actor/Policy producers and effect
settlement remain separate mandatory gates.

The original `ScopeBoundProcessLauncher.execution_profile_ceiling` exposes its
frozen gateway ceiling as read data. It is not a process-start grant or evidence
of OS containment. In particular, a disabled Sandbox's ExecService may have no
execution profile while the original process gateway still holds a managed
ceiling; consumers must inspect the correct owner and Sandbox status separately.

Resume can also bind the current native Policy configuration to that exact
request. `PolicyEngine.configuration_fingerprint` observes ordered native rule
inputs, with at most 256 rules per field and 16 KiB of encoded data.
`PermissionProfilePolicyEvaluator.configuration_fingerprint` includes the live
requested/effective profile and ceiling plus the selected native rule inputs.
The default Workspace Policy selection reads managed rules from its original
settings owner for both observation and evaluation; existing selections thus
honor newly configured denies. Injected custom policy factories retain their
existing evaluation contract and require their own observation entry.

A Policy-bound confirmation requires an explicitly supplied current native
Policy at revalidation. The original Approval owner compares the rebuilt exact
request with its retained fact, including changes while awaiting confirmation.
This fingerprint is a configuration dependency, not an actor admission,
Policy verdict, executable-code identity or external-effect settlement. Those
owner checks remain required before execution.

## 11. Mandatory Enforcement Gateway

Every effectful tool or Product operation uses one gateway:

```python
result = await authorization.execute(
    proposal=tool_adapter.propose(call),
    executor=tool_executor,
)
```

The executor consumes the gateway's frozen canonical action, not the original
mutable tool-call object. Otherwise a caller could obtain approval for one
snapshot and execute another.

The gateway owns this sequence:

```text
1. validate and canonicalize proposal
2. freeze ActionRequest and fingerprint
3. derive resource claims and requested effects
4. compute authority ceiling
5. evaluate policy and existing grants
6. deny, or create/wait for approval if required
7. validate and install any selected grant
8. materialize the executable request again
9. compare the execution fingerprint with the authorized fingerprint
10. re-evaluate if security-relevant state changed
11. execute with the effective PermissionProfile/sandbox
12. publish terminal audit events
```

Step 8–10 prevents time-of-check/time-of-use bugs caused by changed cwd,
environment, symlinks, MCP schemas, workspace identity, or command material.

Tools retain their executors. They no longer each implement their own approval
algorithm.

The current Workspace gateway publishes the following concrete Session event
sequence:

```text
tool_action_frozen
tool_policy_evaluated
[tool_approval_requested -> tool_approval_resolved]
tool_execution_started
tool_execution_completed | tool_execution_failed
```

A denial ends after the policy or approval event because execution never
started. A pre-execution revalidation or observation-hook failure publishes
`tool_execution_failed` with `phase=pre_execution`; an executor failure uses
`phase=execution`. All events for one attempt carry the same action
fingerprint.

Audit transport failure before `tool_execution_started` is fail-closed and the
effect is not invoked. After a successful non-idempotent effect, failure to
publish `tool_execution_completed` is logged but does not turn the committed
effect into a retryable tool failure. If the executor itself fails, that
original failure remains primary and a terminal-audit failure is attached as
diagnostic context.

## 12. Runtime Components And Ports

This is the conceptual durable composition. The implemented local/session
composition is the focused module layout in section 15; it deliberately does
not publish a monolithic `AuthorizationRuntime` object or durable store ports.

```text
AuthorizationRuntime
  |- ActionAdapterRegistry
  |- PolicyRuntime
  |- GrantStore
  |- ApprovalCoordinator
  |- EnforcementGateway
  |- AuthorizationEventSink
  `- PermissionEnforcerPort
```

### 12.1 Policy runtime

```python
class PolicyRuntime(Protocol):
    async def evaluate(
        self,
        action: ActionRequest,
        context: PolicyContext,
    ) -> PolicyVerdict: ...
```

Evaluation is deterministic for the supplied snapshot. The trace is inspectable
and testable without a UI or executor.

### 12.2 Stores

```python
class GrantStore(Protocol):
    async def applicable(self, action: ActionRequest) -> tuple[AuthorizationGrant, ...]: ...
    async def put(self, grant: AuthorizationGrant) -> None: ...
    async def revoke(self, grant_id: str) -> bool: ...

class ApprovalStore(Protocol):
    async def create(self, request: ApprovalRequest) -> None: ...
    async def get(self, request_id: str) -> ApprovalRecord | None: ...
    async def resolve(self, resolution: ApprovalResolution) -> ResolveResult: ...
    async def pending(self, query: ApprovalQuery) -> tuple[ApprovalRecord, ...]: ...
```

Initial interactive sessions use in-memory implementations. Work/daemon uses a
durable implementation with the same semantics.

### 12.3 Reviewer port

```python
class ApprovalReviewChannel(Protocol):
    async def publish(self, request: ApprovalRequest) -> None: ...
    async def withdraw(self, request_id: str, revision: int) -> None: ...
```

Review channels publish resolutions back to the coordinator. They do not
return a boolean directly from `publish()`.

### 12.4 Permission enforcer

```python
class PermissionEnforcerPort(Protocol):
    async def execute(
        self,
        action: ActionRequest,
        permissions: PermissionProfile,
        operation: AuthorizedOperation[T],
    ) -> T: ...
```

Coding may bind process and workspace sandboxing. PPT may bind file/export
constraints. The Harness contract does not pretend that all Products execute
shell commands.

## 13. Events And Audit

Authorization publishes product-neutral events:

```text
authorization.policy_evaluated
authorization.approval_requested
authorization.approval_presented
authorization.approval_resolved
authorization.approval_expired
authorization.approval_cancelled
authorization.grant_created
authorization.grant_revoked
authorization.action_authorized
authorization.action_revalidated
authorization.action_started
authorization.action_completed
authorization.action_failed
```

Each event carries stable references:

- action/request/grant ID;
- actor/session/work references;
- action kind and fingerprint;
- policy code, rule IDs, and risk;
- resolution source and scope;
- redacted resource claims;
- sequence and timestamp.

The common event stream records only a structurally redacted action summary:
the action fingerprint, capability classification, safe command form and
recognized executable/operation names, argument and command counts, Policy
code, Approval ID, execution-profile counts/network mode, and outcome. It does
not contain the complete command, cwd, path or filename, file contents, stdin,
environment names or values, Policy/Approval free-form reasons, exception
messages, tokens, or credentials.

If a deployment needs the original complete command as evidence, it must bind
an explicitly enabled restricted evidence store with separate access,
retention, and redaction policy. The generic Session/Work event stream is not
that store and must never be used as a convenient copy of raw evidence.

Session, Work, daemon, CLI, TUI, and diagnostics project these events rather
than inventing separate approval lifecycles.

## 14. Integration With Existing Loushang Systems

### 14.1 Workspace tools and Coding

Each tool registers an action adapter beside its executor:

| Tool/action | Adapter responsibility |
|---|---|
| `read`, `grep`, `ls` | canonical paths and read scope |
| `write`, `edit` | canonical write set and workspace boundary |
| `bash` | materialized command, cwd, env, stdin, parsed effects |
| Git publish | remote/ref/repository and external publication effect |
| workspace integrate | source workspace, target branch, patch/diff identity |

The Product owns its policy profile, risk copy, and executor binding. Harness
owns the default semantic adapters and grant proposal contract; a Product may
contribute additional typed adapters, but it does not fork the approval state
machine or persist raw command prefixes.

The active mode and a redacted capability summary may be shown to the model so
it can avoid futile calls, but prompts and tool descriptions are advisory.
Enforcement never trusts the model's understanding of its permissions. A
denied or cancelled action returns a structured tool result tied to the action
ID; it is not injected as a second synthetic user message.

### 14.2 Harness TUI

Approval remains a common Harness TUI capability. The current boolean
`ApprovalSurfaceDecision` becomes a typed option selection:

```python
ApprovalSurfaceDecision(
    request_id=...,
    revision=...,
    option_id=...,
    feedback=...,
)
```

The surface reads pending records and can be reopened after `/agents`, session
navigation, or client reattachment. Products may add detail projectors, but
common option semantics and stale-result handling remain Harness-owned.

### 14.3 Multi-agent

A child receives an explicit delegated `PermissionProfile`:

```text
effective child ceiling
  = managed ceiling
  ∩ Product ceiling
  ∩ parent delegated envelope
  ∩ AgentTypeSpec limits
  ∩ workspace/executor limits
```

Child approval is sent to the root approval coordinator with:

- child `ActorRef` and parent chain;
- Agent path and run round;
- tool call/action origin;
- exact action fingerprint.

It is not delivered through the normal model mailbox. Approval does not wake
the parent model. A parent or user may grant only within the child's delegated
ceiling.

### 14.4 Work and Method

Work projects authorization events and owns durable waiting:

```text
running
  -> waiting_for_approval(request_id)
  -> running | denied | cancelled | expired
```

`WorkStepRun.approval_ref` points to the shared approval record. Method may
declare an approval gate, but it does not resolve or persist approval itself.

### 14.5 Daemon

The daemon binds a durable `ApprovalStore` and authenticates review clients.
On restart it:

1. reloads pending requests;
2. restores owning Work checkpoints;
3. republishes still-valid requests;
4. expires invalid requests;
5. rejects stale client responses by revision and fingerprint.

A non-interactive daemon defaults unresolved approval to deny or durable wait
according to the Work profile; it never silently auto-allows.

### 14.6 MCP

MCP uses two separate actions:

1. `mcp.connect`: whether this server/connector is trusted and enabled;
2. `mcp.invoke`: whether this exact server tool call is authorized.

The fingerprint includes server identity, connector identity, tool name, and
schema/version. Managed allowlists and denylists constrain both actions. A
server cannot approve its own invocation unless an explicitly trusted policy
channel permits that narrow behavior.

### 14.7 Extensions

The current “exclusive approval replacement” extension slot is removed.
Extensions may contribute:

- typed action adapters for their own actions;
- bounded decision rules;
- advisory reviewers;
- presentation detail projectors.

They cannot replace `ApprovalCoordinator`, `GrantStore`, or the hard/managed
constraint phase. Contributions declare trust class and failure behavior.

### 14.8 Settings and CLI

The first shared implementation exposes three user-facing permission modes:

| Mode | Approval behavior |
|---|---|
| `standard` | Keep the experience-first default: routine workspace work proceeds; gated effects ask |
| `cautious` | Also ask before direct workspace writes and edits |
| `full_access` | Skip discretionary `ask` results after explicit confirmation |

These modes are live Product preferences, not frozen per-action enforcement
profiles. Coding selects workspace execution authority for Standard/Cautious
and host execution authority for Full Access before authorizing each new action.
`full_access` cannot turn a managed deny into allow or exceed an explicit
executor ceiling, required workspace sandbox, parent delegation, or
`AgentTypeSpec` limits. A managed
`PermissionProfileCeiling` may disable modes; a disabled mode remains visible
with its reason but cannot be selected.

The effective mode is resolved in this order:

```text
session choice
  over project choice
  over user choice
  bounded by the managed ceiling
```

Project and user defaults are persisted in their existing settings layers;
session selection is in-memory. An interactive `/permissions` selection always
applies to the current session immediately. Selecting project or user also
saves that default, before applying the session override. Saving a default
must succeed before changing the current session; errors are not reported as
a successful mode change. This leaves existing project preferences intact
when saving a user default. New sessions continue to use the precedence above.
The underlying SettingsManager scoped setter retains its layer-only semantics.
The Policy wrapper reads the active setting
for every evaluation, so changing a mode affects the next tool action without
rebuilding the tool registry.

`/permissions` is a common Harness TUI center with two tabs:

- **Mode** selects `standard`, `cautious`, or `full_access` for session,
  session plus project default, or session plus user default. `full_access`
  requires a second confirmation when enabling it or saving a persistent
  default, including when the current session is already Full Access.
- **Retained** reopens pending requests and revokes session/project/user
  permissions.

The status line may show the effective mode as `perm=<mode>`. Mode changes
publish the redacted `session.permission_profile_changed` event with previous,
requested, effective, and scope fields.
The refreshed permissions page also retains confirmation of immediate session
application and the saved default, so reopening the page cannot hide that
feedback behind the conversation's transient status line.

Settings additionally expose:

- current authorization mode;
- effective constraints;
- user/project/session rules with provenance;
- active and expired grants;
- pending requests;
- managed fields that cannot be edited locally.

CLI and TUI changes are validated before persistence.
Suggested commands are:

```text
/permissions
/permissions mode <mode>
/permissions grants
/permissions revoke <grant-id>
```

Products may choose aliases, but they operate on the shared runtime.

### 14.9 Recoverable Git Operations Across Shells

Standard mode does not ask merely because Git changes local history or refs.
The same literal Git classification applies to direct execution, POSIX shells,
PowerShell and Cmd. It covers normal inspection, staging, commits/amendments,
branch and tag changes (including force-moving/deleting local refs), merge,
rebase, cherry-pick, revert, non-hard resets, index-only restore, stash
operations (including dropping local stash refs), non-force worktree changes,
remote configuration, fetch/pull, and publication dry runs. Repeated/attached
`-C`, repository paths, understood data-only `-c` options and literal Git-only
command chains/pipelines use the same rules.
Local ref changes leave the Git objects available until pruning; they do not
promise permanent recovery or a new checkpoint service.

The classifier examines every command in a chain, preserving quoted messages
as data. It cannot authorize a non-Git tail, dynamic expansion, mixed pipeline,
redirection, executable config override or unknown Git alias by recognizing
only the beginning of a script. Such scripts retain the dialect's existing
fallback. Managed rules and declared effects are evaluated as before.

Standard still asks for publication, uncommitted/untracked content loss
(`reset --hard`, forced checkout/switch/rm/mv, worktree restore, `clean`, forced
worktree removal), recovery-object/reflog
pruning and explicitly executing additional programs (`rebase --exec`,
`submodule foreach`, `bisect run`, external diff/merge tools). Full Access
continues to suppress discretionary asks within existing execution ceilings.

Settings precedence remains a storage contract. Interactive application
is owned by AgentSessionApprovalRuntime; the pre-session Coding Resume adapter
applies the same selection semantics without granting Resume admission. Git semantic classification remains
owned by Policy, not by the presenter or approval broker. This revises local
interaction and classification only; it does not select a new sandbox mode or
replay persisted approval receipts as authority.

#### Full Access execution selection (2026-10-18)

Accepted contract: a root Coding session's Full Access selection applies to
filesystem tools, shell commands and hosted process starts immediately, without
restarting the session or rebuilding the capability graph. Standard/Cautious
select the workspace profile; Full selects the host profile, intersected with
the immutable Product, injected executor and delegated ceilings. Host access
means POSIX `/`, or Windows drive roots and the workspace UNC share, under the
existing OS account. It does not grant OS privileges or bypass managed denies.
A `required` sandbox retains the workspace ceiling and its existing fail-closed
backend behavior. An enabled `best_effort` sandbox receives the selected scope
through its existing backend; changing modes does not disable the backend.

Coding owns live selection through `CodingExecutionAuthority`. Harness provides
`ExecutionProfileProvider` and `select_execution_profile` to intersect that
selection with the immutable ceiling. ExecService, workspace operations and
the hosted-process gateway consult the same owner. Standard/Cautious file
tools remain confined to the workspace itself; the extra shared Git metadata
roots needed by linked-worktree processes do not grant file-tool access.
The persistent output
adapter forwards the delegate's current profile instead of copying its startup
value. Settings precedence, user-default persistence and Resume admission
remain unchanged.

Process and Exec gateways freeze selection before their asynchronous Policy
and Approval work; switching to Full cannot widen that pending authorization.
Graph-owned filesystem facets read the live selection at their own path
admission boundary. Switching back to Standard/Cautious restricts new
operations; it does not terminate an already running process. The sandbox
scope also intersects any supplied frozen action profile, so an intervening
mode change cannot expand that action's containment scope. No model tool
argument selects the trusted provider or raises its maximum.

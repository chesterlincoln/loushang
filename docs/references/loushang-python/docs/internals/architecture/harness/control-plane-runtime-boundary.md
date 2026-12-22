# Harness Control Plane Runtime Boundary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/control-plane-runtime-boundary.md)

This excerpt covers extension routing. Use [Policy and Approval Redesign](policy-approval-redesign.md)
for authorization and approval contracts.

## Extension Routing

### Route Declarations And Resolved Routes

Harness separates extension-owned declarations from runtime-resolved routes
under
`loushang.harness.extensions.routing`:

```python
@dataclass(frozen=True)
class RegisteredExtensionHandler:
    local_route_id: str
    event_name: str
    handler: Callable[[object, object], object | Awaitable[object]]
    priority: int = 0
    after: tuple[str, ...] = ()
    before: tuple[str, ...] = ()
    on_error: Literal["skip", "fail_chain"] = "skip"
    metadata: Mapping[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class ResolvedExtensionRoute:
    route_id: str
    extension: LoadedExtension
    registration: RegisteredExtensionHandler
    registration_index: int
    source_info: SourceInfo[Path]
```

The resolved route retains the extension object required by the existing
per-extension context factory, provenance diagnostics, and runtime-error
callback. `ExtensionRoutePlan.from_extensions()` compiles registrations once
per extension-set generation and exposes event-scoped resolved routes. Dispatch
receives the request-local context factory; constructing a router for a new cwd
does not rebuild the plan or repeat validation diagnostics.

An explicit `local_route_id` is unique within one extension and event. The
canonical route id is:

```text
<extension_id>/<event_name>/<local_route_id>
```

Each normalized, non-empty component is UTF-8 percent-encoded before joining.
RFC 3986 unreserved characters remain readable; `/`, `%`, `#`, Unicode, and
whitespace are encoded. The `#duplicate-N` suffix is therefore reserved for
planner-generated identities and cannot collide with a declared component.
`route:` references use the encoded canonical id exposed by the compiled plan.

Ordering references use an unambiguous qualified grammar:

- `route:<canonical-route-id>` targets exactly one route;
- `extension:<extension-id>` targets all active routes from that extension for
  the current event only.

Automatic ids such as `legacy-0001` are generated from registration order for
legacy handlers and are not a public cross-extension reference contract.
Explicit duplicate local ids, self references, malformed references, and
missing active references produce distinct diagnostics. A reference to an
inactive optional extension is ignored so disabling an extension does not
create ordering noise.

`ExtensionSurfaceDescriptor` grows the same `after`, `before`, and `on_error`
fields. These fields describe contribution order and remain optional so
existing constructors preserve behavior. `LoadedExtension` gains a defaulted
`handler_registrations` field. Registrations are the authoritative runtime
source after load; `hooks` is a compatibility projection.

For `LoadedExtension(hooks=...)` and legacy extension objects that do not carry
registrations, plan compilation synthesizes registrations in extension order,
mapping insertion order, and handler-list order. When explicit registrations
exist, the loader derives the compatibility `hooks` projection from them;
conflicting dual input produces a diagnostic instead of running a handler
twice.

The contribution API remains source compatible:

```python
api.on("context", handler)
api.on(
    "context",
    handler,
    route_id="redact-secrets",
    priority=20,
    after=("extension:base-context",),
    on_error="fail_chain",
)
```

The existing manifest `handler` field is not a reliable runtime route identity
and is not used for ordering in this batch. Runtime ordering is declared by the
registration API or by programmatic surface descriptors. A future manifest
extension must add an explicit route id and exact API/manifest matching with
unmatched and ambiguous diagnostics; it must not infer identity from an event
or Python function name.

### Stable Ordering

Ordering is compiled per event with these precedence rules:

1. active routes only;
2. explicit `before` and `after` edges;
3. higher numeric priority first among otherwise ready routes;
4. original extension and handler registration order as the final tie-breaker.

The planner computes strongly connected components, preserves edges between
components, and topologically sorts the condensed graph. A ready set uses
`(-priority, registration_index)`. Cycles produce an
`extension_route_order_cycle` diagnostic with the affected route ids; internal
edges of that component are dropped and its routes use priority plus
registration order. Incoming, outgoing, and unrelated acyclic constraints
remain valid. The router never chooses a different winner based on filesystem
enumeration order.

### Dispatch Modes

`ExtensionRouter` provides four product-neutral operations over a compiled
plan:

- `observe`: invoke every route and collect non-`None` results;
- `first`: stop at the first result accepted by an injected predicate;
- `reduce`: let an injected reducer combine each result with opaque state;
- `intercept`: a reduce specialization whose reducer may stop the chain.

The generic reduction contract is:

```python
@dataclass(frozen=True)
class RouteStep(Generic[S]):
    state: S
    stop: bool = False


Reducer = Callable[
    [S, object, ResolvedExtensionRoute],
    RouteStep[S] | Awaitable[RouteStep[S]],
]

async def reduce(
    event_name: str,
    state: S,
    *,
    event_factory: Callable[[S, ResolvedExtensionRoute], object],
    reducer: Reducer[S],
    context_factory: Callable[[LoadedExtension], object],
) -> RouteStep[S]: ...
```

Every route receives an event created from the latest state. A handler result
of `None` skips the reducer. The reducer receives the resolved route so Product
diagnostics retain source identity. Reducers may be synchronous or async;
reducer, event-factory, and predicate errors are Product errors and propagate
unchanged. Only handler invocation is governed by the route's `on_error`.
`stop=True` returns immediately with the latest state. `observe` returns the
ordered non-`None` results and `first` returns the first predicate match or
`None`.

Harness schedules handlers and contains handler failures; Product code
validates and interprets Product-specific results. This replaces duplicated
loops without moving `AgentMessage`, `ToolCall`, session-decision, prompt, or
artifact types into Harness.

`ExtensionDispatcher` remains as a compatibility facade over
`ExtensionRouter`. Its existing `dispatch`, `dispatch_first_truthy`, and
`dispatch_input` behavior remains stable.

When a handler fails:

- `on_error="skip"` records a provenance-bearing diagnostic, invokes the
  runtime error callback, and continues;
- `on_error="fail_chain"` records the same diagnostic and raises a typed
  `ExtensionRouteError` after invoking the callback;
- cancellation exceptions are not converted into diagnostics;
- invalid Product results are reported by the injected Product reducer, not by
  generic Harness routing.

The runtime error callback is best-effort: callback failure cannot turn a
`skip` route into a failed chain. For `fail_chain`, the router always raises
`ExtensionRouteError` chained from the original handler error. The router
catches `Exception`, not `BaseException`, so cancellation, process exit, and
keyboard interruption retain normal propagation.

`ExtensionResourceRuntime` consumes the same compiled route order for resource
hooks but retains contribution aggregation semantics. This avoids a second
ordering implementation while keeping resource result interpretation in the
focused resource runtime.

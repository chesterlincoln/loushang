# ARD-021: Bounded Skill Discovery And Safe Selection

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md)

## Decision

Harness owns Skill discovery policy with a default maximum depth of six, with
root depth zero. Coding supplies explicit settings and Host boundaries without
copying the default. Project Skill roots are `.agents/skills` and
`.loushang/skills`; user roots are `~/.agents/skills` and
`$LOUSHANG_HOME/skills`. Explicit configured user resource roots retain their
Skill subdirectories. Project `skills/` is no longer a default discovery root,
as explicitly requested by the user. A warning supplies a recoverable migration
route; no files, settings, Plugin storage or history are moved automatically.

Ancestor discovery stops at the nearest Git root or explicit Host boundary,
whichever is reached first. Non-Git discovery without a boundary uses cwd.
Only the current Session settings owner supplies configuration; ancestor Skill
roots do not import ancestor settings or other resource kinds.

Depth is a declared search boundary, rather than a fatal budget failure. Native
Skills use bounded breadth-first traversal, shared entry and byte budgets,
shared ignore-work limits, bounded diagnostic detail and immutable inherited
ignore scopes. A discovered `SKILL.md` ends traversal into that directory.
Other Native resources retain their separate budget and discovery semantics.

An incomplete optional Native Skill root has no candidates, bodies, action
captures or load handles. Its precedence rank suppresses equal and lower rank
Skills conservatively. Higher complete ranks and ordinary Session operation
remain usable on first startup. Refresh must be complete before publication;
failure retains the previous generation. Cancellation, deadlines, identity or
link changes, authorization failures, unknown I/O failures and required-source
failures remain fail closed.

## Version And Authority Boundary

New discovery runs publish Catalog selection record v3 through Resources Graph
v5. Owner-native evidence binds source snapshots, root coverage, policy and the
selected Catalog fingerprint. `complete=False` retains its discovery meaning;
it is never rewritten to pass a legacy reader. The same owner evidence gates
bootstrap, projection, statuses and body consumers. Recursive owner freezing
includes the evidence. Existing source/body/receipt records retain their v2
format and exact digest, length, generation and ownership checks.

Legacy Native requests without an explicit Skill policy retain the strict v2
route. Legacy v2/v3/v4 Graph readers reject selection v3, including custom
captures. New readers also work with complete legacy snapshots. Thus the new
partial-safe selection rule cannot silently alter an old reader's contract.

Old TSV/JSON listings retain absolute paths, fields and five statuses, omitting
new suppressed records. `report-json` and the SDK report expose coverage,
observations, suppression and diagnostic summaries without loading bodies.
An unavailable explicit Skill command is consumed with a typed reason before
any model request.

## Alternatives And Consequences

Increasing only the old depth budget retains startup failure and unbounded
enumeration hazards. Treating every incomplete root as empty could promote an
unintended lower-rank Skill. Marking an incomplete Catalog complete would change
legacy guarantees. Scanning ancestor resource directories would import unrelated
extensions and settings. These alternatives were rejected.

The two Native budgets bound their respective resource kinds independently;
combined work can reach both limits. Conservative rank barriers can suppress
Skills in complete lower roots. Reports expose why. No platform execution
claim follows from path-only tests; native platform verification is recorded
separately.

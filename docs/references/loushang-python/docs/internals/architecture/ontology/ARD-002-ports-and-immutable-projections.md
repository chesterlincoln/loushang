# ARD-002 · 存储端口与不可变投影

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-002-ports-immutable-projection-and-sqlite-v2.md)

## Decision

Ontology is split into domain contracts, pure domain services, and adapters.

The dependency rules are normative:

1. Domain packages do not import storage adapters.
2. Query does not import a concrete adapter.
3. Memory and SQLite adapters do not import or delegate to each other.
4. Ontology does not import Harness, HarnessWork, Method, Product, or a
   domain package.
5. `ontology.core` does not exist. It is not a compatibility namespace.

## Fact Commit Boundary

`facts.ports` owns `FactReadStore`, `FactStore`, `StoredFact`, `FactCommit`,
atomic `FactSelection`, and the stable conflict error. `facts.commit` owns pure
commit planning, journal validation, lineage validation, and bitemporal
selection.

`prepare_fact_commit(...)` receives an explicit fact-journal snapshot and
committed-batch identities. It returns `PreparedFactCommit` without changing
state. Each adapter applies that plan atomically using its own storage
mechanism:

- `MemoryFactStore` updates only its own collections;
- `SQLiteFactStore` plans and writes inside one `BEGIN IMMEDIATE` transaction.

SQLite does not mirror a `MemoryFactStore`, subclass an object store, or call a
private method on another adapter.

## Projection Boundary

Materialization returns a `ProjectionSnapshot`, not a sealed mutation object.
The snapshot contains only frozen values:

- `ProjectedObject`;
- `ProjectedProperty`, which stores a canonical JSON value and returns detached
  JSON trees;
- `ProjectedLink`, which stores detached link properties;
- `ProjectionState` with immutable build coordinates. Source cuts and origins follow [ARD-004](ARD-004-schema-identity-semantic-references-and-source-input-cuts.md).

Materialization uses detached inputs, including an atomic `FactSelection` and any required mapped source snapshots.
It validates object type, inherited property declaration, value type, required
and unique properties, link endpoint types, link cardinality, required links,
and cross-source conflicts. It cannot write Facts or projection storage.

`ProjectionReadStore` is the query port. `read_snapshot()` captures one
immutable graph so a multi-step query cannot mix two concurrent replacements.
`ProjectionStore` adds exactly one write operation: `replace(snapshot)`.
Replacement is infrastructure state installation, not business CRUD. It
atomically replaces the complete serving graph; there are no public create,
set-property, link, unlink, or delete commands.

Bitemporal coordinates are chosen when the snapshot is materialized. Query no
longer has an `AsOf` step that could imply a sealed snapshot contains other
valid-time views. A different valid or recorded time requires another
snapshot.

## Failure And Freshness Contract

See [ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md)
for materialization and freshness, and [ARD-005](ARD-005-source-aware-sqlite-v3.md)
for the physical SQLite layout.

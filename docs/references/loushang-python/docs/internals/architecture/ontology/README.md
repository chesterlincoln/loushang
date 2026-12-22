# Loushang Ontology Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/README.md)

## Accepted Direction And Implementation Boundary

[ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md)
defines how application-version source mappings and multiple systems of record
will enter materialization. It separates business-state ownership
(`StateAuthority`) from FactStore's semantic-record authority, adding immutable
mapped source inputs, and separating a projection's build cut from observed
freshness. It is tracked in
[#439](https://github.com/zhnt/loushang/issues/439).

The implemented ARD-003 foundation includes materialization correctness
(atomic Fact selection, immutable build coordinates, explicit Fact freshness,
and snapshot-consistent SQLite reads), stable semantic identity, and declared
state ownership (now carried forward by schema v4 and schema-diff v4), plus
the Memory-only source composition and origin-contract slices. They add
concrete source bindings, full mapped object/property/link snapshots,
`MaterializationCut`, complete operational origins, explicit authority failure
contracts, and source-head freshness.

[ARD-004](ARD-004-schema-identity-semantic-references-and-source-input-cuts.md)
closes the first runtime identity boundary: schema owns the single-package
`SchemaIdentity`; Facts and source bindings target it explicitly; Fact
assertions use stable semantic IDs; and a selected source cut includes coverage
and the exact mapped-payload digest while freshness continues to compare cheap
observable heads. Whole-snapshot materialization accepts only complete source
coverage.

ARD-005 replaces the undeployed SQLite v2 physical layout with one v3 format
that round-trips exact source cuts, `FactOrigin`, `SourceOrigin`, and
`SchemaDefaultOrigin`. ARD-006 defines a serializable adapter manifest,
structural Product-hosted protocol, and public output conformance boundary;
Ontology still does not run vendor code. ARD-007 permits an exact old-schema
Fact selection to be validated for a target schema through a content-addressed
receipt recorded in the materialization cut. Change sets, logic bindings,
derived computation origins, source write routing, multi-package dependency
profiles, full Fact journal migration, and deployment switching remain deferred.

ARD-009 defines the first executable identity boundary. A source record is
scoped by source instance, binding, record type, and source key; only an
explicitly confirmed resolution may become a canonical UUID.

ARD-010 defines the current Profile v2 contract. Source instances select
bindings through locked Adapters, and an optional Crosswalk lock validates
deployment, namespace, revision, content, and selected source scope. It still
does not load endpoints, credentials, stores, or Adapter implementations.

ARD-011 defines a pure package artifact and exact dependency-closure check. It
does not merge Schemas, resolve versions, publish artifacts, or alter the
single-Schema runtime and Deployment Profile.

ARD-012's ontology-owned Phase 2 slice is implemented. Published
`ActionDefinition` values belong to compiled Schema v4 and package content; a
pure planner validates one exact Profile, Projection guard, and detached Fact
selection before emitting a deterministic guarded Fact batch. Derived state is
not writable and source-backed Actions fail explicitly until the locked write
capability and Product-hosted adapter slice exists. Authorization remains
outside Ontology. External acknowledgement, cross-authority Actions, overlays,
sagas, and generic effect DSLs remain deferred.

## Runtime Shape

```text
OntologyPackageArtifact --> compiled Schema ---------------------+
DeploymentProfile v2 --> validated Schema + source instances ---+
locked CrosswalkSnapshot --> Product-hosted adapter -------------+
Source system -------------> Product-hosted adapter              |
Product-hosted adapter ----> Manifest + MappedInput -------------+
                                                               |
Fact Producer -------------> FactStore --> FactSelection -------+
                                                               |
CompiledOntologySchema -----------------------------------------+
                                                               v
                                                    +-------------------+
                                                    | Pure Materializer |
                                                    +-------------------+
                                                               |
                                                               v
                                       ProjectionSnapshot + MaterializationCut
                                                               |
                                                atomic replace | read
                                                               v
                                                     ProjectionStore
                                                               |
                                                               v
                                                    QueryRequest/Result
```

A failed materialization or projection replacement cannot undo an accepted
Fact batch. A later Fact commit or source revision never mutates the installed
snapshot's build coordinates. Callers compare its cut with explicitly observed
Fact and source heads through `evaluate_projection_freshness(...)`.

The implemented ontology-owned Action path is separate from materialization:

```text
ActionRequest + DeploymentProfile v2
ProjectionSnapshot + exact FactSelection
                |
                v
        +---------------------+
        | Pure Action Planner |
        +---------------------+
                |
                v
 OntologyFactEffect(FactBatch + expected watermark)
                |
       guarded commit
                v
            FactStore
                |
       later materialization
                v
        refreshed Projection
```

## Dependency Direction

```text
schema.identity ----------------------> Foundation JSON
schema compiler/diff -----------------> schema.identity + Foundation JSON
facts.model --------------------------> schema.identity + Foundation JSON
facts.ports --------------------------> facts.model
facts.commit -------------------------> facts.model + facts.ports
source.model -------------------------> schema.identity + Foundation JSON
source.adapter -----------------------> source.model + schema.identity
identity -----------------------------> Foundation JSON
package ------------------------------> schema + Foundation JSON
deployment.model ---------------------> schema.identity + Foundation JSON
deployment.validation ----------------> deployment.model + schema + source
                                       + identity
projection.model ---------------------> schema + Foundation JSON
projection.ports ---------------------> projection.model
projection.materializer -------------> facts.ports + source
                                       + projection.model + schema
projection.revalidation -------------> facts + schema + materializer
action ------------------------------> deployment + facts + projection
                                       + schema + source
query --------------------------------> projection ports/models
storage.memory -----------------------> facts + projection ports/models
storage.sqlite -----------------------> facts + projection ports/models + schema

domain packages -X-> storage
query           -X-> storage
memory adapter  -X-> SQLite adapter
SQLite adapter  -X-> memory adapter
ontology        -X-> Harness / HarnessWork / Method / Product
schema / source / facts / projection / query / storage -X-> identity
facts / source / identity / projection / query / storage / deployment
                -X-> package
schema / source / facts / projection / query / storage / deployment
                -X-> action
```

Product or domain adapters may depend on public Ontology contracts when they
need semantic typing. Ontology does not depend back on an execution runtime or
product subsystem.

## Source Ownership

- `schema/`: drafts, stable semantic identity, StateAuthority declarations,
  compiler, immutable schemas, diagnostics, and diff;
- `facts/model.py`: immutable Fact envelope, typed assertions, provenance, and
  FactBatch;
- `facts/ports.py`: Fact read/write ports, stable commit values, and atomic
  `FactSelection`, including explicit guarded Action commit;
- `facts/commit.py`: pure commit planning, journal validation, lineage, and
  bitemporal selection;
- `source/`: immutable schema-bound source authority bindings, mapped
  object/property/link snapshots, exact content-digested cuts, declared
  coverage, observable source revision coordinates, adapter manifests, and
  detached conformance checks; no concrete connector;
- `identity/`: immutable deployment-scoped explicit crosswalk snapshots,
  source-record identity, resolution states, and a read-only resolver port; no
  matching, review, mutable registry, or persistence service;
- `package/`: one compiled Schema, exact package dependency locks, canonical
  artifact digests, and pure closed-set validation; no registry, version solver,
  multi-Schema composition, Alignment payload, or Standards payload;
- `deployment/`: immutable Schema/Adapter/Crosswalk artifact locks,
  source-instance/binding selection, opaque store references, and pure
  compatibility validation; no runtime loader or deployment service;
- `action/`: strict request/guard/plan contracts and pure ontology-owned
  `SetProperty` planning; no Store access, authorization, source write, Product,
  Harness, or HarnessWork execution;
- `projection/model.py`: immutable object, property, link, build state,
  value origins, materialization cut, freshness observation, and snapshot;
- `projection/ports.py`: projection reads and atomic replacement;
- `projection/materializer.py`: schema validation and deterministic snapshot
  construction;
- `projection/revalidation*.py`: immutable schema-revalidation receipts and
  pure validation of an exact Fact selection against a target schema;
- `query/`: immutable requests/results, fluent builder, and reference evaluator;
- `storage/memory.py`: independent reference Fact and Projection adapters;
- `storage/sqlite.py`: direct SQLite Fact and Projection adapters plus physical
  compatibility failures.

The complete package deliberately has no `ontology/core/` directory.

## SQLite v3

The only supported physical identity is `loushang.ontology.sqlite`, version 3,
with `storage_layout=source-aware-projection`. Any other storage version or
layout is rejected; there is no v2 compatibility reader or migration path for
development stores.

```text
ontology_metadata       ontology_schema
semantic_facts          fact_batches
projection_metadata     projection_source_inputs
projection_objects
projection_properties   projection_links
```

`authority_objects`, `mutation_journal`, and `projection_unique_values` are
not part of the current layout. Every projected object, property, and link
stores a constrained origin kind plus strict kind-specific JSON. Startup
reconstructs the public snapshot and rejects missing cuts, malformed origins,
or origin/cut mismatches.

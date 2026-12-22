# Loushang Architecture Scope Diagrams

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/subsystem-diagram.md)

## Reading Rule

This document shows ownership and major semantic relationships. It does not
duplicate the exact physical Python import graph. For observed imports, use the
generated
[Current Package Dependencies](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/generated/current-package-dependencies.md).

Every diagram states its view and state. `A --> B` has only the meaning written
on that edge; composition, runtime interaction and import dependency are not
interchangeable.

## Current Semantic Runtime And Composition View

```mermaid
flowchart TD
    CODING["loushang.coding\nProduct composition"]
    HARNESS["loushang.harness\nexecution governance"]
    AGENT["loushang.agent\nmodel-tool loop"]
    AI["loushang.ai\nproviders and streaming"]
    HTUI["loushang.harnesstui\nconversation UI composition"]
    TUI["loushang.tui\nterminal substrate"]
    HWORK["loushang.harnesswork\ndurable Work facts"]
    WORK["loushang.work\ncompatibility only"]
    METHOD["loushang.method\nwork contract and plans"]
    CHANNEL["loushang.channel\nboundary values and delivery"]
    ONTOLOGY["loushang.ontology\nsemantic facts and projections"]
    FOUNDATION["loushang.foundation\nstrict values and observability"]
    HOSTING["loushang.hosting\ndefault-dark local child mechanism"]
    APPHOST["loushang.apphost\ncomposition and lifetime"]
    APPSERVER["loushang.appserver\nprotocol and transport"]
    APPSERVICE["loushang.appservice\nhosted Session and MuxSpace"]

    CODING -->|composes| HARNESS
    HARNESS -->|executes one prepared run through| AGENT
    AGENT -->|streams through| AI
    CODING -->|explicit hosted composition| APPHOST
    APPHOST -.->|hosted application lifecycle| APPSERVICE
    APPHOST -.->|optional connection adapters| APPSERVER
    APPSERVICE -->|implements service ports defined by| APPSERVER

    CODING -->|binds conversation UI| HTUI
    HTUI -->|uses terminal primitives| TUI

    CODING -->|optionally binds durable work| HWORK
    WORK -->|forwards compatibility surface to| HWORK
    CODING -->|optionally consumes plans from| METHOD
    CODING -->|selects boundary adapters from| CHANNEL
    CHANNEL -->|carries accepted Work/runtime views from| HWORK

    ONTOLOGY -->|uses strict values from| FOUNDATION
    HARNESS -->|explicit default-dark Worker adapter| HOSTING
```

The diagram intentionally omits many direct physical imports and Foundation
edges. It describes the primary semantic path and owner relationships.

## Current Architecture Scope Tree

```mermaid
flowchart TD
    LOUSHANG["Loushang"]
    CODING["Coding"]
    HARNESS["Harness"]
    AI["AI"]
    AGENT["Agent"]
    TUI["TUI"]
    HOSTING["Hosting"]
    APPHOST["AppHost"]
    APPSERVER["AppServer"]
    APPSERVICE["AppService"]
    OTHER["Channel / Method / HarnessWork / Ontology / ..."]

    LSP["coding.lsp"]
    ARCH["coding.arch"]
    MULTI["harness.multiagent"]

    LOUSHANG --> CODING
    LOUSHANG --> HARNESS
    LOUSHANG --> AI
    LOUSHANG --> AGENT
    LOUSHANG --> TUI
    LOUSHANG --> HOSTING
    LOUSHANG --> APPHOST
    LOUSHANG --> APPSERVER
    LOUSHANG --> APPSERVICE
    LOUSHANG --> OTHER

    CODING --> LSP
    CODING --> ARCH
    HARNESS --> MULTI
```

Nested scopes own internal architecture but inherit placement and cross-sibling
dependency governance from their parent.

## Dependency Policy Summary

```text
Product composition -> Harness -> Agent -> AI -> Foundation

HarnessTUI -> Harness + TUI
HarnessWork -> Harness
Work compatibility -> HarnessWork
Ontology -> Foundation
Harness -> Hosting
AppHost core -> standard library and injected ports
AppService -> AppServer contracts
```

Optional AppHost adapters compose services and transport. The core remains independent of concrete Products, Hosting and UI frameworks. See [AppHost](apphost/README.md), [AppServer](appserver/README.md) and [AppService](appservice/README.md).

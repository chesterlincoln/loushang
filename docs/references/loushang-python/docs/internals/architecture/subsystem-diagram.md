# Loushang 架构范围关系图

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/subsystem-diagram.md)

## 读图说明

本文展示职责归属及主要语义关系，而不重复精确的 Python 物理导入图。实际观测到的导入关系见生成的 [当前包依赖图](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/generated/current-package-dependencies.md)。

每张图均说明其视图与状态。`A --> B` 只表示该边标注的含义；组件装配、运行时交互和导入依赖不能互换。

## 当前运行时语义及装配关系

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

该图有意省略了大量直接的物理导入关系及指向 Foundation 的边。它描述主要的语义链路及职责归属关系。

## 当前架构范围树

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

嵌套范围负责自己的内部架构，但所在位置及跨同级范围的依赖管理继承自父范围。

## 依赖规则摘要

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

可选的 AppHost 适配器负责装配服务及传输。Core 保持独立，不依赖具体 Product、Hosting 或 UI 框架。参见 [AppHost](apphost/README.md)、[AppServer](appserver/README.md) 和 [AppService](appservice/README.md)。

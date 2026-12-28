# 07 子系统职责与依赖关系

模块边界取决于谁有权解释和改变状态。下表用于确定新增功能应落在哪个位置，也用于检查通用模块是否依赖了某个具体产品。

| 模块 | 负责 | 职责范围之外 |
| --- | --- | --- |
| Foundation | 严格 JSON 值及可观测性基础 | 领域对象与产品策略 |
| AI | 模型协议、认证、流式响应 | Agent 的下一步行动 |
| Agent | 模型与工具循环、消息和事件 | 会话治理、宿主生命周期 |
| Harness | 会话、工具、审批、资源和多 Agent 协调 | 领域提示词、交付标准 |
| Method | 方法定义、编译与计划 | 实际执行结果 |
| HarnessWork | Work 事实、查询、回放及可选的 Goal 协调 | 领域验收规则 |
| Ontology | 语义事实、投影与查询 | 外部业务系统的修改权限 |
| Channel | 指定边界上的订阅和投递 | 强制转发每一次会话交互 |
| Hosting | 本地进程、端点和子会话 | 选择产品与工具策略 |
| AppHost | 产品目录、路由、运行时绑定和释放 | 传输、界面和业务判断 |
| AppServer | 协议、连接和客户端契约 | 托管会话的业务状态 |
| AppService | 托管会话、连接附着和执行协调 | 产品实例的最终释放 |
| TUI | 终端输入、布局、渲染和回放 | 会话运行状态 |
| HarnessTUI | 通用会话交互和终端组件装配 | 产品专用展示与操作 |
| Coding | 编程领域的策略、工具、交付语义和装配 | 跨产品执行机制 |

## 依赖如何检查

```mermaid
flowchart TD
    P["Product 适配器"] --> H["Harness"]
    W["HarnessWork"] --> H
    H --> A["Agent"]
    A --> M["AI"]
    M --> F["Foundation"]
    O["Ontology"] --> F
    H -.->|可选 Worker 适配| G["Hosting"]
    UI["HarnessTUI"] --> H
    UI --> T["TUI"]
    S["AppService"] --> C["AppServer 契约"]
```

箭头从使用方指向所依赖的契约，只列关键约束。AppHost 核心通过注入的接口访问产品，由外围适配器连接 AppServer 或 Hosting。Harness 的 Worker 适配默认不启用。旧接口 `loushang.work` 仅用于兼容已有调用方。

例如，新增子 Agent 取消能力时，技术协调属于 Harness，子任务对目标达成的影响由工作记录和产品规则解释。若取消实现直接导入 Coding，其他产品就无法独立使用它。

**设计依据**　[子系统](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/subsystem.md) · [关系图](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/subsystem-diagram.md) · [职责表](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [宿主决策](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md) · [进程托管](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-002-hosting-top-level-placement.md)

---

[← 总体架构设计](06_architecture_overview.md)　·　[目录](00_index.md)　·　[AI 模型接入 →](08_ai.md)

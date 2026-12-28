# 34 Rust 工程结构与依赖

> Rust 实现建议 · 尚未验证，供工程设计评审。

建议使用一个 Cargo workspace 管理 Rust 工程。先明确对外行为和禁止的依赖关系，再决定哪些模块需要独立 crate。多份文档可以描述同一个 crate 内的不同职责，公开接口也不必等同于目录结构。

## 第一版如何划分

| 建议单元 | 保留的职责 | 依赖约束 |
| --- | --- | --- |
| `loushang-foundation` | 严格 JSON 值、路径和租约原语、可观测性基础 | 避免引入 AI、Harness 和具体产品 |
| `loushang-ai` | 模型标识、调用、认证接口、流式事件 | 可以独立使用，不引入会话和产品 |
| `loushang-agent` | 模型与工具循环、消息和事件 | 依赖 AI，工具执行通过接口注入 |
| `loushang-harness` | 会话、能力、策略、执行准备与协调 | 依赖 Agent，不导入具体产品或工作管理 |
| `loushang-coding` | 编程领域规则、产品适配与可选能力装配 | 依赖通用接口，代码分析和语言服务可选 |
| CLI 可执行程序 | 参数解析、选择已装配的产品、呈现结果 | 组合具体实现，业务逻辑留给所属产品 |

上述划分先覆盖一次本地会话。最小 CLI 可以显式装配 Coding。检查模块独立性时，移除 Coding 依赖后应仍能分别构建和调用 AI、Agent 与 Harness。默认 CLI 是否在没有任何产品时仍提供完整会话，是 [Product 与 OEM 装配](11_product_oem.md) 中保留的设计问题。

## 何时拆出新的 crate

需要持久化工作时，将 HarnessWork 放在 Harness 之外。Method 与 Ontology 继续保持独立的职责边界，普通对话无需引入它们。若提供托管入口，AppServer 声明契约，AppService 实现服务，AppHost 通过受控装配连接各端口。AppHost 核心不依赖具体产品。

Foundation 不管理会话或产品的资源生命周期。优先让只有一个调用方的内部细节保持私有，避免为每种工具、事件或配置增加独立包。

## 依赖检查示例

假设要在会话取消时中断长命令。若 Harness 为此需要导入 Coding 的命令类型，应重新检查接口。更合适的方向是由 Harness 定义面向执行的取消操作，Coding 把领域意图映射为对应的执行标识。这样其他产品也能复用取消规则。

工程评审时应同时检查每个单元的直接依赖、可选功能打开后的传递依赖，以及客户端与服务端是否共享同一份协议定义。具体库和版本待依赖范围确定后选择。

**设计依据**　[运行期资源](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/machine-local-runtime-storage.md) · [依赖方向](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/subsystem-diagram.md) · [子系统](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/subsystem.md) · [Harness 职责](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [AppHost](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md) · [循环归属](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)

---

[← CLI、TUI 与 GUI 交互](33_clients.md)　·　[目录](00_index.md)　·　[Rust 执行与资源管理 →](35_rust_runtime.md)

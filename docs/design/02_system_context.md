# 02 使用场景与系统边界

以一次仓库分析为例，用户先问“这个项目怎么运行”，随后要求定位失败用例、分头检查相关组件，最后修复并复验。这些请求可以发生在同一会话中，涉及的系统职责却逐步增加。

| 请求 | 需要的协作 | 用户能核对的结果 |
| --- | --- | --- |
| 解释已有信息 | 产品组织上下文，Agent 调用模型 | 回答及其引用的材料 |
| 在仓库中定位失败 | Harness 根据当前授权提供读取和执行能力 | 命令是否获准、已知的运行状态、输出和退出结果（若已退出） |
| 分别检查多个组件 | 主 Agent 按需委派，子 Agent 在分配的范围内执行 | 各子任务的结果、失败或未完成状态 |
| 修复并按要求交付 | 产品选择方法，Work 记录执行，Goal 按证据推进 | 修改内容、复验范围、未满足的要求 |

## 系统与外部参与方

用户通过客户端提交意图和授权。SDK 调用方可以直接使用公开契约。两种入口都要说明自己代表谁、在什么范围内提出操作。模型提供商、操作系统、仓库和外部工具各自拥有独立状态。

- 模型服务返回文本或工具调用请求。请求能否执行，由实际执行端的策略和授权决定。
- 执行环境产生真实副作用。客户端断开后，进程可能仍在运行，重新连接时应先查询现状。
- 外部仓库保存实际文件。工作记录可以引用某次修改，却无法保证此后文件始终未变。

## 哪些能力可以分开使用

调用方可以直接使用 AI 接口，也可以为 Agent 提供一次运行所需的参数。通过 AppHost 创建、打开、恢复或迁移会话时，调用方须明确指定 Product。客户端可提前解析默认选择，AppHost 不会自行回退到其他产品。

移除 Coding 后，通用机制仍应允许其他产品接入。完全没有 Product 时如何持续对话和恢复会话，现有 AppHost 契约没有给出这条路径。该问题保留在 [Product 与 OEM 装配](11_product_oem.md) 中。

**设计依据**　[Coding 场景](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/loushang-coding-system-context.md) · [托管边界](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/system-context.md) · [工作示例](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [运行路径](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md) · [多 Agent](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/README.md) · [产品绑定](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md)

---

[← 产品定位与目标](01_product_definition.md)　·　[目录](00_index.md)　·　[术语与概念定义 →](03_glossary.md)

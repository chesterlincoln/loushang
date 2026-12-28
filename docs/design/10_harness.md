# 10 Harness 执行管理

Harness 让不同产品共用一套执行规则。以 Coding 为例，产品决定一次仓库分析需要哪些工具、如何组织提示词。Harness 在会话内绑定这些选择，检查操作是否获准，并负责在取消或结束后清理运行资源。

## 从会话到一次运行

| 环节 | Harness 的职责 | 产品提供的内容 |
| --- | --- | --- |
| 解析配置 | 按声明的作用域组合配置，解析运行参数 | 产品字段、默认值、模型选择规则 |
| 准备资源 | 发现资源，核对依赖和准入条件，绑定可用能力 | 资源来源、启用策略和领域工具 |
| 接收输入 | 预检、排队、构造输入并报告是否受理 | 领域命令、输入解释及提示词 |
| 发起运行 | 用 `AgentRunSpec` 描述运行条件，调用 `run_agent`，接收 `AgentRunResult` | 需要注入的回调与行为选择 |
| 结束 | 协调事件、取消和资源释放 | 对结果的领域解释、交付与展示 |

## 如何处理重试与刷新

重试协调器记录当前尝试次数、退避等待和取消状态。每次重试只等待一次。等待过程中收到取消时，应阻止下一次尝试。某项外部操作是否可以重试，还要依据该操作的结果和副作用判断。

仅刷新资源时，依次准备、加载、发现和提交。涉及扩展替换时，要区分两条路径。

- 支持分阶段重载时，先准备候选版本并预检声明，成功后再发现资源、暂存绑定。运行时与资源一起发布后，旧上下文才失效，并按逆序清理。发布前失败，旧版本继续服务。
- 旧式兼容路径先使旧上下文失效，再刷新并重新绑定。该路径无法提供相同的失败回退保证。

## 依赖约束

Harness 调用 Agent，不能反向导入 Coding、Method 或 HarnessWork。工作执行器通过上层装配获得可调用的会话接口。新增一个工作方法时，产品只需调整绑定，基础会话执行路径应保持可用。

**设计依据**　[扩展代次](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/extension-generation-lifecycle-boundary.md) · [资源刷新](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-resource-refresh-boundary.md) · [Harness](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/README.md) · [职责表](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [回合编排](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/host-turn-session-orchestration-core.md) · [运行契约](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/README.md) · [会话装配](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-product-runtime-composition-boundary.md)

---

[← Agent 执行循环](09_agent.md)　·　[目录](00_index.md)　·　[Product 与 OEM 装配 →](11_product_oem.md)

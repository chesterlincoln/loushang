# 11 Product 与 OEM 装配

Product 决定一项操作在特定领域里意味着什么。OEM 为某个发行版本选择可用产品、默认值和品牌。AppHost 根据调用方已选定的产品建立运行实例。三者分别负责领域判断、发行选择和实例管理。

## 目标装配流程（以 Coding 为例）

1. 发行配置列出允许的产品。客户端解析用户选择或预设默认值，得到明确的 `product_id`。
2. AppHost 从已准入的目录查找产品描述符。描述符提供标识和兼容信息，查询目录无需创建运行实例。
3. 产品工厂根据当前配置和资源创建运行时。Harness 提供能力依赖检查和绑定机制，产品指定领域策略。
4. AppHost 维护该会话的产品绑定，明确由谁在最后关闭实例。同一作用域内，后续客户端通过准入后复用活动绑定。

创建请求按 `(product_id, creator_scope_id, operation_id)` 识别重试。相同标识与相同意图复用候选项，意图冲突则拒绝。

若未选定产品，AppHost 不会自行回退到 Coding。创建、打开、恢复和迁移都遵循这条规则。

## 增加能力与切换产品

假设用户在编程会话中需要把分析结论输出为幻灯片。若 Coding 允许挂载相应能力，生成文件后仍由 Coding 解释当前会话。若要把文件交给另一个产品继续编辑，应明确交接文件引用和用户意图，由目标产品建立自己的会话。这里假设存在演示文稿产品，基准版本尚未确认提供该产品。

## 待确认的共同设计问题

通用组件不依赖 Coding。若进一步要求在未装配任何 Product 时仍能持续对话，就要为默认策略、会话身份、资源准入和恢复指定责任方。第一版保留单个产品会话只有一个活动产品的规则，避免在 Harness 中暗藏默认产品逻辑。

**设计依据**　[创建契约](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/contract-model-a0.md) · [产品定义](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/glossary/loushang-product.md) · [运行时](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/product-runtime-core-boundary.md) · [会话装配](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-product-runtime-composition-boundary.md) · [路由与绑定](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md) · [配置](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/product-configuration-runtime-boundary.md)

---

[← Harness 执行管理](10_harness.md)　·　[目录](00_index.md)　·　[Coding 产品架构 →](12_coding.md)

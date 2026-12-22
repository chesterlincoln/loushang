# ARD-003 · 模型提供方与模型的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/ARD-003-provider-model-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/coding/ARD-003-provider-model-boundary.md)（机器辅助翻译）

## 背景

`loushang-coding` 需要支持扩展侧提供商注册，同时重用 `loushang-ai` 作为权威 AI 基础层。

`loushang-ai` 已经有一个结构化的 provider/model 配置系统：

- `Provider`
- `Endpoint`
- `Model`
- 端点级 `auth`，`compat`和 `defaults`
- 模型级 `compat` 和 `defaults`
- `models.json` 作为结构化的 provider/endpoint/model 注册表来源

`reference coding agent` 暴露了一种带有奉承的提供商配置形状的方便 `registerProvider(name, config)` API。这个形状不是 `loushang` 的正确内部模型。盲目将提供商配置平整为 `reference CLI` 形状会削弱 `loushang-ai`，使多端点或端点特定行为更难保存。

同时，一个基于 dict 的 API 仍然对扩展有用，因为它很容易进行序列化，加载和动态构造。

## 设计决策

### 1. `loushang-ai` 负责提供商和模型的规范定义

`loushang-coding` 将 `loushang-ai` `Provider -> Endpoint -> Model` 关系图视为规范内部代表。

规范配置来源仍为 `loushang-ai` 模型配置，包括 `models.json` 和任何产生 `Provider`，`Endpoint` 和 `Model` 对象的注册表加载器。

### 2. 允许使用符合 Loushang 原生格式的字典输入

`ExtensionAPI.register_provider(name, config)` 可能接受一个 dict，但该 dict 是 loushang 原生提供商配置形状，而不是引用风格的平面提供商配置。

命令模式应与 `loushang-ai.models.json` 和
`Provider -> Endpoint -> Model` 关系图：

- 提供商级显示元数据映射到 `Provider`
- `endpoints` 映射到一个或多个 `Endpoint` 对象
- 端点级，`api` 级，`baseUrl` 级，`auth` 级，`authOverride` 级，`compat` 级，`defaults` 级仍是端点级关注事项
- 端点 `models` 映射到 `Model` 对象
- 模型级 `displayName`、能力、定价、`compat` 和 `defaults` 仍然是模型关注问题

诏书是方便的 serialization/configuration 入口。支持引用实现的平面 `registerProvider` 配置不是承诺。

### 3. 类型化输入优先使用原生 `Provider`

如果一个扩展可以构造原生对象，它应该通过一个 `Provider` 对象。

原生 `Provider` 输入绕过 dict 解析，并注册为 loushang 原生配置。

### 4. 提供商及模型注册与 API 流、OAuth 注册分离

Provider/model 配置不应该成为模型注册表，流式输出传输和登录行为的混合包。

这些关切应分开处理：

- 模型注册表: `Provider -> Endpoint -> Model`
- API 流提供商：显式 API 提供商注册
- OAuth 提供商：显式 OAuth 提供商注册

如果将来的便利 API 将这些顾虑分组，它仍应保留这些单独的内部注册，不应将 provider/model 配置定义为引用风格的扁平字。

### 5. 对齐提供商的生命周期语义，保留自身配置结构

`loushang-coding` 可以对齐高层扩展生命周期行为：

- 注册待加载时间
- 运行时绑定后的即时注册
- 清理由扩展来源未注册
- loushang 原生提供商数据有意义的 replacement/override 行为

这种对齐仅限于外部可观察到的生命周期语义。

它不得要求将 `loushang-ai` `models.json`，`Provider`，`Endpoint`，`Model`，模型注册表加载器或请求解析语义改变为引用实现的奉承形状。

### 6. 如需兼容参考实现，由独立适配器负责

如果直接引用实现扩展迁移变成要求，引用风格的平面提供商配置，应该用一个明确的兼容性适配器来解析，而不是核心 `ExtensionAPI.register_provider()` 路径来解析。

适配器可能将引用风格配置转换为 loushang 原生提供商，API 提供商和 OAuth 提供商注册。

## 影响与取舍

- `loushang-ai` 仍然独立有用，并且比引用实现的提供商配置更具表现力。
- Extension 提供商诏令仍然是可能的，但是他们的模式跟随 loushang，而不是引用实现。
- Provider/model，API 流提供商和 OAuth 提供商职责保持隔离。
- 未来提供商的工作应该参照这个边界来评价，然后在核心扩展 APIs 中加入更多的引用型字段。

# ARD-003：AI 核心冻结契约

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/ARD-003-core-freeze-contract.md)

## 设计决策

`loushang.ai` 保持简单的函数 API，不引入 `AIClient`、管理器、服务、外观层、容器、事件总线、插件生命周期或依赖注入抽象。

冻结的核心遵循以下决策：

1. 公共调用仍为 `get_model(...)`、`complete(...)`、`stream(...)` 和 `complete_structured(...)`。
2. `Model` 保持为数据对象，不增加 `model.complete()` 或 `model.stream()` 等外观方法。
3. 只有一个默认的全局 `ModelRegistry`，在首次模型查询时延迟初始化。
4. 默认注册表加载内置的 `models.json`，以及按稳定顺序排列的 `~/.loushang/models/*.json` 用户 JSON 文件。
5. 高级调用方及测试仍可使用自定义的 `ModelRegistry`，但不增加 `DefaultModelRegistry`、`CustomModelRegistry` 或 `RegistryManager` 类型。
6. 移除旧版兼容性、协议/方言投影、模式版本迁移及已弃用的选项别名，不予保留。
7. `CallOptions` 是核心唯一的调用选项契约。
8. 核心提供商适配器支持 `complete` 和 `stream` 两种调用模式。`complete()` 不要求 `model.capabilities.stream`；而 `stream()` 要求该能力。
9. 平台配额及提供商账户服务移出核心。核心仅保留响应的 `Usage` 及费用计算。

## 决策依据

公共契约保持调用路径简洁，并尽早拒绝无效选项。核心保留经过验证的可靠性机制，例如原始数据片段、有界队列、可见输出前重试、取消、类型化错误、结构化输出解析、工具调用组装、用量、追踪信息脱敏及凭据存储安全性。

目的在于：增加一个使用现有外部 API 协议的模型，主要应通过修改 JSON 完成，而非修改 Python 适配器。

## 影响与取舍

收益：

- 普通用户的调用路径较短，无需了解注册表或提供商内部细节。
- 模型注册表只有一种规范的运行时文件格式。
- 提供商适配器针对一个选定的 API 接收一个经过规范化的请求对象。
- 显式指定但不受支持的选项在提供商调用前失败，而不是被静默忽略。

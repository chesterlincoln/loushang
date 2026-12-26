# P01.1d · 有效配置与发送目标

[目录基准](declarations.md)和同版 lane/gui 的 docs/internals/architecture/ai/domain-model.md、domain-model-uml.md、loushang-ai-public-api-design.md 都要求按模型身份冻结端点、能力、默认值与上游 ID。调用时不得重新选择端点。文档未指明同名默认值冲突顺序和可选上游 ID 在源数据中的字段名。

仅为核实这两处歧义，核对 lane/gui@0ab5bc1c26d9 的 src/loushang/ai/model/loader.py 对 upstreamId 和 defaults 的字段约束、registry.py 第 183–214 行的有效默认值。未参考 Python 测试或示例。端点先给默认值，模型再逐字段覆盖。上游还有按协议、能力和 coding 通道派生的建议值。需分别判断显式声明与启发式选择。Rust SDK 应给调用方稳定的生效配置，不能从一个通道名称自行推断任务或授权。

| 事实 | cb4e125c6 的差异 | 验证方向 |
| --- | --- | --- |
| 本地 ID 与 upstreamId 分离 | 扁平外部声明读取 upstreamId，内置声明始终用本地 ID 发送。当前固定数据无该覆盖 | 以不同值核对 resolve、upstream_id、prepare 的 model 及适配器绑定 |
| endpoint 和 model 可分别声明 defaults | 当前内置只读模型的 maxTokens 或 maxOutputTokens 和 reasoningEffort。无端点继承，缺少 temperature、contextWindow 的语义 | 一项被覆盖，另一项保留，同层别名冲突失败，显式调用选项优先。上下文预算与实际输出限制区分 |
| 参数与能力和协议相容 | 当前优先按合并后能力检查。协议不支持参数时部分声明不会进入报文，推理开关与 effort 还存在差异 | 当前样本按实际声明核对。遇到不能执行的参数需给调用方明确的处理结果。模型与协议实际兼容性还须在 P01.2d 验证 |
| 配置承载与实际用途 | Python 保留厂商链接、系列、别名等描述信息。Rust 不应从别名或 preferred 猜测端点 | 逐字段登记，独立校验受支持的声明，不能让未知行为字段悄悄生效 |

## 独立调用实验

cb4e125c6 的独立归档仅在副本修改内置数据。端点添加 1024 输出上限和 high 推理，单个模型声明不同的 upstreamId 与 100 输出上限。测试只调用公开 Catalog 与 HttpAdapter::prepare。cargo test --frozen --test declared_route 的三项断言均失败。实际准备的报文使用本地名称，缺失端点推理等级，兄弟模型默认上限为 None。模型自有的输出上限 100 则正确保留。这个反例没有访问真实服务。样本与测试的 SHA-256 依次为 4476dc1f58bbe81cb21191cdb71361de8db77098c92a5af467dd415d21fa92a9、de6b0f8b773484203f767bdf6a6f7aac4e8c05535ba93b26a37ad8bd414f241e。

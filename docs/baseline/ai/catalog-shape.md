# AI28 · 模型声明中的具名对象

[整改 AI-01](../../remediation/01-ai.md) · [黑盒提案](../../proposals/catalog-shape.md) · [评审记录](../../reviews/ai/catalog-shape.md)

## 需求与边界

使用 SDK 的应用要在替换目录前发现声明错误。把字段位置当作名称，可能使缺少字段名的配置生效。若项目恰好替换了用户使用的完整模型 ID，应用就可能在下一次选择时看见错误来源或价格。这是配置准入缺陷。仅凭装载成功不能推断已有凭证被转移或请求已发送。

核对 zhnt/loushang 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，与 R2 起点相同，以下文档在工作树无改动。

- [公开设计](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/loushang-ai-public-api-design.md#catalog-loading-and-binding)要求严格校验支持的字段，在注册时绑定端点、计算默认值并冻结查询。
- [领域模型](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/domain-model.md)给出提供商、端点、模型树及三段身份。上游设计未规定 Rust 的扁平声明和错误行列。未查 Python 实现、测试或示例，未验证 Python 接受或拒绝哪些输入。

## P01.1 · F05

Rust 基线 `31cac9ac4293fa292fc57fcd2cac6a943d28f9d3`。[AI01](../../design/ai/01-catalog.md)要求外部以 bindings 字段承载列表，[AI04](../../design/ai/04-layers.md)要求所有层验证通过才返回新快照，[AI09](../../design/ai/09-validation.md)定义类型、内容、重复及定位错误。[AI26](../../design/ai/26-package.md)由宿主发布、核准及重绑。核对旧验证时要区分数组作为合法列表和作为对象的错误替代。

| 位置 | 旧路径与缺口 |
| --- | --- |
| 外部根与绑定 | [三个入口](../../../src/ai/catalog.rs)和[分层](../../../src/ai/catalog/layers.rs)共用 [load::external](../../../src/ai/catalog/load.rs)。Overlay 与 Binding 的派生解码可按字段顺序解释数组。deny_unknown_fields 仅约束未知字段 |
| 模型内部 | [DeclaredCapabilities、Defaults、Pricing](../../../src/ai/catalog.rs)也可接受对应位置序列。旧 [catalog_inputs](../../../tests/catalog_inputs.rs)检查错类型、重复值和空值，缺少能被按顺序成功解释的反例 |
| 内置 | load::trusted 下 Builtin、Provider、Endpoint、Entry、Credentials 同样派生，模型声明复用上述三类。动态名称、headers 与 adapter 经过 unique 的映射访问。须核对各具名值，不能因固定样本有效就假定拒绝非法形状。认证和提示仅可来自编译数据 |
| 消费 | 旧 [分层](../../../tests/model_layers.rs)和 [SDK](../../../tests/sdk.rs)已验证部分错误、地址变化及绑定复用。仍需在发送已开始且未结束时验证形状失败、保留原选择及显式撤层 |

[审计反例](../../package-audit/probes.md)可由 data/lab.json 只改变一处重现。新增探针还应提供字段齐全的绑定和能力对象，保持语义有效，把每个对象依次换成等值的位置数组，以排除缺字段或内容冲突造成的误判。验证结果见评审记录。

当前只解决目录装载。账号与工作区切换、历史迁移和三协议实际请求留给 AI-02、H-04 及 APP-01，四端切换仍需 P08 联调。

## 内置路径复核

在同一 Rust 基线上，用完整合成树逐项替换一次。根、提供商、端点、模型、各级认证、两级默认值、能力和价格共 11 个等值数组都被 [trusted](../../../src/ai/catalog/load.rs) 接受。六个动态映射原本已拒绝数组和转义同名，适配提示仍作语义检查。防止配置错误污染进程级缓存需要同时约束两个入口。固定编译样本目前有效，未发现正在使用的 44 项中含此类格式。

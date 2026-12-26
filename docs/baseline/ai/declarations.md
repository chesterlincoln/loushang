# P01.1d · 目录声明、认证与传输边界

版本为 [lane/gui@0ab5bc1c26d9](README.md) 的公开 AI 设计。下列依据均相对于 docs/internals/architecture/ai，Rust 对照 582b7c28e。沿用用户指定的公开配置样本，未依据 Python 测试、示例或实现推导断言。

| 上游合同 | 已验证的现状 | 必须处理的差异 |
| --- | --- | --- |
| domain-model.md 的 Provider、Endpoint、Model，loushang-ai-public-api-design.md 的 Catalog Loading And Binding | 内置 provider 树编译进库，外部使用扁平 bindings 声明，加载时冻结协议、URL、能力、价格与默认值。查找不读密钥 | 区分来源数据格式和有效绑定。明确不承诺读取 Python 配置文件。已知字段须严格校验。内置声明使用有序映射时要核对重复键是否静默覆盖 |
| Authentication Boundary 要求模型、端点、提供商按优先级整项选择认证，不能改写主凭证头 | 当前 load::Entry 没有认证字段。builtin 在迭代模型前只按端点和提供商择一，固定样本 44 条均未提供模型级认证。审计代码也仅比较端点或提供商 | 当前数据一致不能证明优先级正确。构造无真实密钥的合成声明检验模型级覆盖、缺失、格式错误及受保护头。区分静态可信声明和项目输入，后者不能声明密钥变量或自动取密 |
| Adapter Config 与 Model Identity 要求端点和模型配置绑定，协议未知选项必须失败 | 当前按模型覆盖端点适配提示，再校验结果。静态头限定键名。运行时 HttpAdapter 仅提供 API Key 与 Bearer 的基本形态 | 核实被覆盖的非法声明、静态头值、认证变量、实际认证与协议兼容性。调用级 headers、OAuth 额外头和自定义适配优先级转 P01.2d，不把环境变量名称当成实际授权 |
| 价格、能力和默认值应一致，运行时不二次选端点 | 当前外部类型拒绝未知字段与危险头，具备 context、maxTokens、推理等级和有限非负价格约束 | 产品层需区分未知与免费，调用层预检和实际发送必须采用同一生效配置。切换、授权失效与失败回退联调归 P01.3 |

现有验证对内置样本的双向核对包括 tests/catalog.rs 的 provider、endpoint、model 遍历和 src/ai/catalog/audit.rs 的能力、费用、传输与认证映射。外部样例 data/lab.json 使用保留示例域名，测试只检查声明和离线准备。下一节点的测试须独立构造违反规则的样本，不能仅统计数据条目或用当前解析器自产预期值。

## 实验与分工

AI07 先验证三层认证的整项选择和受保护头。582b7c28e 独立副本中，给 deepseek 的 openai-completions 端点及 deepseek-v4-pro 分别加上合成声明，原有 deepseek-flash 继承端点。只调用 Catalog::builtin、resolve 和 authentication，后者在 v4-pro 上实际给出 SYNTHETIC_ENDPOINT_KEY，预期为 SYNTHETIC_MODEL_KEY。隔离样本 SHA-256 为 d04b4952fe2936e4d37d0b23ffecc076689c02592a2bfe89f666812e9b9c83ad。没有读取任何凭证、发送请求或更改仓库中的 data/models.json。主样本不触发该反例。

AI08 继续核对其余字段，包括端点 defaults 与模型 defaults 的合并、上游 ID、被覆盖的适配提示、静态头值、URL 环境引用、重复键、能力、价格与外部输入。上游允许仅有环境引用，当前 Rust 冻结实际目标地址。变更地址的授权与宿主装配必须另验。

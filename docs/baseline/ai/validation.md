# AI09 · 目录声明完整性与 P01.1d 剩余覆盖

依据 [lane/gui 0ab5bc1c26d9](README.md) 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 中 Catalog Loading And Binding、Adapter Config，以及同目录 domain-model.md。按[声明基准](declarations.md)继续。上游要求支持字段严格校验，模型调用使用已冻结的端点和有效配置。Rust 外部输入遵循自己的 bindings 格式和 Explicit 契约。当前没有从外部文件构造可信声明的入口。

## 数据差异

将 data/models.json 与同提交 src/loushang/ai/model/models.json 按字节核对，SHA-256 均为 f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247。下表按原文件逐层汇总出现次数，缺少的字段不能仅凭实有样本验证。标为描述的字段不参与 SDK 自动选择或凭证决策。

| 层次 | 固定样本中已见字段 | 处理依据及缺口 |
| --- | --- | --- |
| 根与提供商 | providers。12 份 displayName、website、endpoints，11 份 auth | 认证继承由 AI07 验证。提供商名称和网站是描述，当前忽略额外键，认证字段写错可能不报错 |
| 端点 | 14 份 displayName、api、baseUrl、models、adapter，region 7、preferred 12、docs 13、lane 2、baseUrlEnv 1、auth 2、headers 2 | preferred 不能消除歧义，docs 不能改变传输目标。区分名称、地址、静态头、环境名和适配提示。上游允许单独使用地址环境引用，Rust 仍要求编译时明确 HTTPS 地址，变化由宿主授权 |
| 模型 | 44 份 displayName、family、capabilities，alias 26、lastUpdated 8、defaults 41、pricing 28、adapter 16、knowledge 4 | 别名、知识与更新信息是描述，不能改写稳定三元组。原始样本无重复模态或推理等级。缺价格不表示免费。查验模型能力、价格、协议能力和显式声明格式 |
| 反例 | 使用 AI08-I1 的 src/ai 及其内部虚构提供商数据，仅在隔离目录增加测试 | 根层误放 auth、提供商 autH、端点 prefered、模型 upsteamId、环境变量名 9BAD、originator 含换行、input 重复 text 均被接受。仅验证装载，未实际发送报文 |

原反例片段 SHA-256 为 681b15b91e7adaed201b087493c0166489e20c559bcacc521fba432b555b96c4，失败日志为 3e24e3bb2cd71654a0191b0717bc98b5797e2834174d69a3e1880565cbd7f769。拼写错误是否应阻断、描述字段保留范围、显式空值的兼容性和外部无效声明的错误分类待设计评审。原 AI01 评审结论不结转，查找、分层、区域、认证及默认值在 R2 下分别留证，仍需跨项复核。

## 旧审查的对象核对

- AI01-D 与 D2 的身份、筛选、排序、错误和 select_model 已由 P01.1a 对应。原入口 src/lib.rs、src/ai/mod.rs 与依赖表 Cargo.toml 仍需在包级隔离和 SYS 联合检查中核实，不能只按局部测试通过判定。
- AI01-I 与 I2a 的外部声明、追加冲突、data/lab.json、extend_catalog、生成和读取路径由 AI04、AI05 和 AI09 共同覆盖。旧提案已由正式设计 01、04、05、07、08 及后续严格校验契约逐项取代。源文件涉及 src/ai/catalog.rs 和 catalog/load.rs。
- AI01-I2b 的字段核对和测试对应 catalog/audit.rs、tests/catalog.rs。旧审计未覆盖有单独模型认证、端点默认值或上游名称的样本。需连同 AI07、AI08 的合成反例和固定数据逐项核对。旧 D、I 的 Kimi 超时不能用后来的局部回执覆盖。

外部公共入口的独立对照实验也能加载 input、output 和 reasoningEfforts 重复的绑定。缺失价格与明确零价能区分，负价格与错误币种被拒绝。本节点的目标是让使用者在发布前可靠校验配置。实际计费和不完整用量另外归 P01.2c。

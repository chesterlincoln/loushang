# G03 · 单份外部模型目录的受限消费

[系统任务](../../work/05-release.md) · [宿主契约与复验](../../proposals/g03-catalog.md) · [R02 多来源任务](../../work/01-runtime.md)

## 来源和消费方

Rust 取 `fa3f9aeaeafa419a78eb6d9f1b61c87271d9b62e`。核查指定 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 工作树，AI 架构文档与子系统定义未修改。仅核对设计与公开契约，未读取 Python Tests、Examples 或实现。

- [子系统职责](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/subsystem.md#L77-L89)把严格 JSON 基础能力放在 Foundation，业务字段由领域层规定。[目录加载与绑定](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/loushang-ai-public-api-design.md#L65-L81)要求严格验证，单一注册表负责构造有效绑定和只读索引。
- [领域模型](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/domain-model.md#L53-L65)定义多来源整项替换和同层冲突。Rust [AI01](../../design/ai/01-catalog.md) 另有显式严格追加，外部格式仅允许扁平 bindings。[AI04](../../design/ai/04-layers.md) 的分层构建与追加不同，加载范围、容量、发布和授权均由宿主决定。[AI09](../../design/ai/09-validation.md) 约定原始行列、内容错误、绑定冲突和旧快照保留。此处没有引入文件版本号或 Python 格式兼容承诺。
- [G02 放行范围](../../reviews/system/launch.md) 中 AI 查询和 Foundation 各自可独立使用。目录部分只需 serde、serde_json、url；基础值只需 serde、serde_json。G03 验证两者在宿主的组合。AI 不反向依赖 Foundation，Foundation 不解释模型或建立绑定。

## 实测差异

用 [lab.json](../../../data/lab.json) 在干净下游分别调用公开 SDK 与 [F01](../../design/foundation/01-json.md)，只用合成内容。

| 输入 | 观察 | 后果 |
| --- | --- | --- |
| 有效清单后加 1 MiB 空格 | SDK 接受，F01 默认报 Bytes | 宿主须在调 SDK 前限制整份原文字节，读入端仍须限读 |
| 价格 input 写作 `0.10000000000000001` | SDK 价格为 f64 0.1，F01 报 Number | 现有有限非负价格不受 F01 十进制回写约束。不能拿通用值整树预解码作为目录准入条件 |
| 显式加载后再次追加同一模型 | Duplicate 的 Display 和 Debug 均含输入的合成模型 ID | SDK 需要结构化身份，宿主对外只报冲突类别 |
| F01 分类与 AI09 的行列 | F01 的 Error 不含位置。SDK 直接在原文判定未知字段、解码后重名及对象形状 | 在同一份原文上先计量，再按原契约解码，避免丢失位置或重复字段 |

G03 本片针对宿主手中一份完整候选，覆盖失败、恢复和只读快照。R02 另接分层的逐份计量、来源、回退和整批发布。U49 仍需受信读入、去重、文件数和批次总量、更新及撤销，U12 核验使用前授权。此处不关闭这些任务或插件、会话、服务的 G03。

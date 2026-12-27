# G03 · 宿主追加一份外部模型声明

[来源与实测差异](../../baseline/ai/g03-catalog.md) · [单份准入契约](../../proposals/g03-catalog.md) · [评审记录](../../reviews/system/launch.md) · [公开示例](../../../examples/host_catalog.rs)

## 使用

宿主手中已有只读目录和一份完整的 UTF-8 声明时，调用 `loushang::apphost::catalog::extend(&current, text, limits)`。输入格式沿用 [AI01](../ai/01-catalog.md) 的外部 bindings。宿主先限制实际读取量，确认没有截断，失败时保留旧目录。成功返回新候选，宿主核对来源后决定是否切换。原目录和已持有的模型仍有效。追加不会覆盖已有身份，也不授予读取密钥或发送请求的权限。

在仓库根运行 `cargo run --frozen -p loushang --example host_catalog`。示例把 version 加到有效清单中，定位到第 2 行字节列 11，保留原 44 项。去掉未知字段后加入 lab:west:writer，得到 45 项。示例退出非零时请检查错误，输出可能不完整。第三方程序直接匹配 `Result<Catalog, Rejection>`，无需解析示例文本。

| 宿主收到的 Rejection | 怎样处理 |
| --- | --- |
| InvalidLimits | 修正 [Limits](01-json.md) 的字节、深度或值数配置 |
| Limit | Bytes 定位到首个预算外字节，可能在多字节字符中。Depth 或 Values 定位到超额项起点，对象成员取键的起始引号。缩小输入，或确认接收端允许后调整限额 |
| Format | 用 [AI09](../ai/09-validation.md) 原始行列核对语法、具名对象和字段。转义后重名、字段别名重复、位置数组和未知版本字段均会拒绝 |
| InvalidCatalog、Duplicate、EndpointConflict | 分别检查声明内容、完整三段身份和同一端点的配置，不为这些业务错误猜测行列 |

位置按原文 LF 换行，行从 1 开始，列是字节位置，可以为 0。不要按屏幕字符数截取原文。Display 和 Debug 均不包含输入内容或模型 ID。直接使用 SDK 的调用者应注意 `CatalogError::Duplicate` 含原始身份，不应直接写入诊断。

## 怎样保留目录语义

- [Foundation](../../../src/foundation/json/mod.rs) 统一核准配置、输入字节数和逐项深度与数量。严格解码器与目录接入层共用配额，独立构建无需装入宿主。[目录接入层](../../../src/apphost/catalog/measure.rs)迭代跳过字符串内的转义对和标点，在根、非空容器首项和逗号后的新项分别扣减一次。对象在键处计入对应值，冒号后不再扣减。空容器没有子项，同一项同时耗尽时先报深度。计量仅用常量额外空间，耗时随原文字节数线性增长。它不判断语法和数域，畸形文档可能先报超额。
- [AppHost](../../../src/apphost/catalog.rs) 将计量通过的同一借用原文交给 `Catalog::with_json` 一次强类型解析，保留目录的有限价格规则和原始位置。先解成通用 Json 会拒绝部分合法价格，重编码还会改变位置。宿主将错误映射为脱敏类别，只有超限才扫描前缀换算字节位置。原 SDK 的依赖、公开操作和字节输入约定均不变。
- [公开测试](../../../tests/host_catalog.rs)核对原绑定、普通清单往返、价格、配额、错误和末项失败后的恢复。每次调用同步处理一份候选，不执行文件访问、后台刷新或持久写入。失败后可修正输入重试。对已加入的身份再次追加会冲突。分层整项替换参见 [AI04](../ai/04-layers.md)，不能用循环追加代替。[批量刷新示例](../../../examples/catalog_reload.rs)复用单份计量与脱敏规则，并增加来源下标、总量上限和整批切换。实际受限读取和可信来源映射由 U49 继续验证。

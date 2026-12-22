# 诊断信息的导出

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/diagnostics-export-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/diagnostics-export-boundary.md)（机器辅助翻译）

`loushang.harness.diagnostics.export` 拥有可重复使用的诊断信息档案机制。它写一个确定性集的归档成员，保护归档成员名称，在写入前同时编辑文本交付物和 JSON 值。Archive 发布使用私有的同目录临时文件，fsync 和原子不取代发布，因此失败或碰撞的导出无法曝光部分 ZIP 或覆盖已有的交付物。发布在无置换操作前后验证临时对象的文件标识；归档成员名在 POSIX 和 Windows 语义下都是可移植相对的路径。

低级档案写入方不决定产品的存储根目录，文件名称，软件包标识，README 措辞，JSON 战地约定或交付物。较高层次的 Loushang Product 系列操作提供标准 `DiagnosticBundleProfile`，一个 Product 可以替换。

## Harness 契约

Harness 导出 API 接受：

- 明确输出路径；
- 产品 -- -- 预测的清单和诊断 JSON 值；
- 可选名称文本交付物；
- 用于测试或更严格的部署的可选时钟和编辑功能。

它总是拒绝存档成员名中的绝对路径和父级 traversal。默认的编辑递归适用于其键识别凭据的结构值以及常见的无记名令牌文本表单。产品可能会增加更严格的编辑，但不能不慎选择退出默认重排。

写入方拥有无诊断信息服务查找和无产品序列化。失败的产品序列器必须先由产品处理后再引用写入方；它不能回到档案中无限制的 `repr()`。

## 标准产品组合包

`loushang.harness.diagnostics.export_diagnostics_bundle` 供应标准 `$LOUSHANG_HOME/state/diagnostics` 输出，`loushang-diag-*` 名称，README，camelCase 清单，最新 debug/trace 快照以及标准诊断序列化。会话会话记录和提示词草案被排除在外。

标准 CLI 操作创建了一个短寿命 `RuntimeResourceOwner`，只接收其 `ArtifactSnapshotStore` 投影。负责方将运行租约和具体 ArtifactStore 组成一个应用生命周期。CLI 装配根将已解析的调试和追踪目录绑定在该投影中，因此叶导出国不能选择或拓宽文件系统根目录。可观测性输入必须首先成为以可移植来源信息为界限的 `redact` 交付物；档案通过 ArtifactStore 完整性检查读取它们，并且从不直接与一个活接收端竞态。操作通过其 `RuntimeScope` 拥有的同样已解析的 `PlatformPaths`，因此没有叶导出国重新解释环境变量中操作。默认管理的归档家族在成功发布后应用年龄，计数和总字节保留，同时保留新的输出。明确输出路径是调用方拥有的，从未包括在自动保留中。

这些是共享的 Loushang 宿主契约而不是 Coding 语义。研究，设计，PPT，OEM-configured 产品和扩展可以使用默认配置或注入另一个 `DiagnosticBundleProfile`。自定义配置默认值与项目相关输出；标准配置明确选择用户- global 平台根目录。

已删除的 `loushang.coding.diag_export` 外观接口不保留。Coding CLI 调用的 Harness 操作直接，保留现有的档案模式。

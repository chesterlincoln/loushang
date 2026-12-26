# CP03 · 谁可以调整方法和检查产物

[现状](../../baseline/production/method-choice.md) · [提案 D01–D08](../../proposals/coding-method-choice.md) · [任务 B](../../acceptance/product.md)

设计未通过。作者 coding_method 自评后，每版由两位未参加开发的 Codex 分别审查整卷。D1 为 design_a49、design_b49，D2 为 design_a52、design_b52。两版均缺 DeepSeek 和 Kimi，沿用 [HOST09 的外送限制](../hosting/private-state.md)。未进行正式实施。仓内现状和提案第三行将未入库的整改文档链接改为路径提示，原卷保留送审时的导航。

## 审查决定

1. D1 作者认可受信内存方案，A、B 均退回。采纳 A01、B03。示例输出会让调用者以为补丁已通过实际检查。新断言拒绝旧文案，D2 的两个入口都明确说明模拟范围。不能把示例输出作为交付依据。
2. 采纳 B01、A03、B02。两种来源必须经过同一组实际断言。四个有意改错的版本曾逃过旧检查。D2 对同一错误实现重新核对检查门槛、证据数量、暂停前的生产对象和历史实施者。内置和本地两套配置各九项和示例通过，四个漏检与另外两项变异均被发现，导入 AppHost 被编译器拒绝。
3. 采纳 A02、B04。区分 LLVM 的 LF/LH 315/315 与去重后 307 个 DA 位置均命中。没有分支覆盖结论。Crapper 最高 8，Dryer 在 0.8 阈值下没有候选，仅针对三个原型文件。
4. D2 作者与 A、B 对同一卷 68 件均限定通过。沿用 M01 验证图，产品定义允许的两段检查组合，在内存保留方法来源、既往实施者和原生产对象。检查强弱只在封闭的两种组合间可比。不能用名称、数字主体或演示向量充当真实授权。

按提案 L1–L3 保留 AG-03、C-01 的身份和能力依赖。H-07、C-03、C-07 在实际恢复、第二产品和多产物交付前分别验证。未操作产品 UI，未运行模型或对仓库生成补丁。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
a5ea9fcaed62b2029ee8ed1fa17d1237c91155084af7dc4fbe0aa0bfc1362dd5 CP03-D1/request.txt
8c6e084f0e9c9f931201022321da805229103fee2f48d94f190bcb7be9d50a4f CP03-D1/manifest.txt
b336f96cca06a23ad56873951cf8b947e652b5d5d1f580b26b0de677b0430360 CP03-D1/self.md
b9263acf6dfb224729209b0322082644dc48e77bfe162adc7996481eefe61072 CP03-D1/design-a.md
7a0e8612d4c964ced05640c69a979a04288299985e80cf79ad24000e187ce45c CP03-D1/design-b.md
aa186da51f0968b0d1f81c6c785eec4969c0336d39b3b394caadd3dd3df00903 CP03-D2/request.txt
9f2721478d62eabda0c94c5669f19c5d9f0298eb76f8d78cde667e687899e5c0 CP03-D2/manifest.txt
efbab034d388bb3d76d29763d09fe1ce3d6e3c25a92c42e3a58335a1ec342c44 CP03-D2/self.md
bb13bc0b201d951d6bb19b15ac4c4fc7fb3fad180846b9182ae39eca1a0bada5 CP03-D2/design-a.md
227e258d7f90b020e040d9c8bc5c8519ca9fdbe42c161aa5535c3dd57b478451 CP03-D2/design-b.md
```

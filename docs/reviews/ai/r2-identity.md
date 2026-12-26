# P01.1 · AI01 稳定身份与离线查找复审

## AI01-R2-D1 自评

本次仅复审三段身份、精确与简写选择、公开列举及错误。原型来自当前分支 d4ada1d11，提案、目录、测试和示例摘要与原 AI01-D2 对应。AI01-D 超时不能结转。上游依据为 lane/gui@0ab5bc1c26d9 的 architecture/ai/domain-model.md。按完整身份恢复，允许歧义时提示人选择，不允许按显示名或剩余同名线路恢复。授权、分层覆盖与协议实际调用须独立验证。

Codex 重跑隔离原型的四项测试和示例。使用者可以从两个候选中精确指定 Anthropic 线路，简写返回歧义和非零退出。类型只收完整身份，使用者不能绕开校验直接改字段。工程上原型线性搜索仅适合验证行为。测试尚需同一 provider 和 model 下只替换 endpoint 时旧 ID 不能回退的直接反例，并验证大小写与标点。示例的顶部命令预期返回非零，应同时展示成功用法。设计在此范围可行，产品内身份、同 ID 切换与凭证授权分离，未验收外部目录校验和 44 项元数据。

三方设计通过，范围限离线身份及查询。DeepSeek 在 2026-12-26 00:55:41–00:55:54 UTC 通过，Kimi 在 00:55:41–00:57:23 UTC 通过。保留 builtin 的 Result，原因是内置声明也需校验，不能因编译时嵌入就将错误改为 panic。采用精确查询一致性、大小写和非 ASCII 负例。示例沿用成功与失败两种退出码，核对歧义时的候选输出，不新增 CLI 协议。正式文档已区分身份和授权。归档 R2/AI01-R2-D1，历史 d4ada1d11 的 src/lib.rs、src/ai/mod.rs、src/ai/catalog.rs、tests/catalog.rs、examples/select_model.rs 和补充测试，摘要如下。

```text
2388267f62797978a7961b21af9e2607929b66948c1a2dda990f57af07e6e3a8  tests/identity_r2.rs
8fd3222d40ce7a0269dd0c32d25b8f89a339d52f8448cccd5100cdaa450ea778  results.txt
71d63e64c49d342c0525de472badb64488a79f437e0ceab3f6d9511c258532e2  request.txt
85a98ec65a674f2a3152ae35b1717b87eefc21564412231060263e45cdc4cd69  deepseek.md
1444e840801c7b3909be8b0fe22604923c29835ad943dd961b41d9a2b7c82333  kimi.md
```

## AI01-R2-I1 自评

Codex 保留当前正式实现。完整查询严格解析三段后用排序索引精确查找，简写只匹配 provider 与 model，唯一时才返回。格式非法、无匹配和歧义分别报告。解析无需打开目录，查询没有网络副作用。与旧原型的四项契约测试及新增退役端点、字符集和全目录精确查询一致性断言通过。相关 14 项、Clippy 和示例通过。示例正确区分精确成功和歧义退出，文档提醒身份不能代替授权。自评通过仅限查找能力。原型只有三个示例 ID，正式元数据、装配和历史隔离另验。

### AI01-R2-I1 结论

三方明确通过本次身份和查询实现。2026-12-26 UTC，DeepSeek 00:58:22–00:58:43、Kimi 00:58:22–00:59:35 均确认精确恢复、拒绝回退、歧义排序与完整示例，均返回规定末标记。DeepSeek 建议直接在 Display 展示候选，保留结构化候选及由交互层决定如何展示，避免将大量标识无条件拼入日志。采纳 Kimi 的三候选建议，单独用外部声明验证同名端点列表的完整性，不改变已审源码。

归档 R2/AI01-R2-I1 的输入、结果及回执 SHA-256 如下。

```text
c1f5c91a028ddb9e580a39aa32971518c473c3bdd0cfd221a68890132dd0b1c4  docs/design/ai/01-catalog.md
9e96f0362ee8947bf525210f9542f18617e80988e5e77a7ea1d9f0a04988847a  src/ai/catalog.rs
f52929a4e81c50ddd8da8c0da4889d28a8ca371cf857ccd6116771adeed0fc16  tests/catalog.rs
beb5387917115d3f56072e4a48b774abcff0daa7d00befcbbc1ab34ec58a891e  tests/identity_r2.rs
8930255371ad3fde47234bafecb23a13abdbf8607db1ec97be69458796aa6b08  examples/select_model.rs
cf67b9a6321ed2908e2ccd103a75127775664425a55aba58c0e1333a51b9fb5f  request.txt
eea2c06c9ba2cb757dffdda6130cf8a56dcca2c362abcba7d837539e529a73db  results.txt
8f56bf4ac13f6fa6213e03147f7f94977e9009597117dd1751d9a2537d57d119  deepseek.md
7be9b991116c2b3b872031fd62f71f383170db91c4c4975119c631d149a8abb9  kimi.md
```

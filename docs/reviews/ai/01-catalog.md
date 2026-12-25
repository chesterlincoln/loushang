# AI 01 模型目录与身份评审

## 第一轮自评

- 产品和用户。目录离线可用，示例展示筛选和歧义后的操作。错误调试格式不适合生产，正式实现应让调用者直接显示可理解的错误并支持传播。
- 架构与工程。保持模型只读、调用时不重新解析。完整身份应可在不查询目录时独立解析。需给显式加载自定义来源提供 API，禁止隐式读取工作区配置。
- 测试。原型仅三个绑定，不证明上游元数据的准确性或凭证隔离。生产验证需独立比较所有条目与来源，检测同一 JSON 对象内重复键，验证无效输入不改变旧快照。

## AI01-D 送审清单（SHA-256）

```text
50c517f0b888dacd90db9aa1bfda3ca1eba7ce1feb57ba84467780ca1f47f7b0  docs/proposals/ai-catalog.md
476e0b1d1edd3d444d009dcc8e60713572bebaaa5dfa51132e764e0d85d6dbd2  docs/baseline/ai/README.md
753aefdac221ecf72adb886f405a49ba76c2515428fc6cbe47d4bbfc2cc718ac  Cargo.toml
3f4d0af6e0d3c5b70a4f27a5d8f7799ef185412ce1472b648992744ed9c97ac5  src/lib.rs
52a3260d3f0f41eadb1a9b06dbce73358cd6e94f37fd43423055aee6b90f6e8d  src/ai/mod.rs
c289f9aa9984306955ba5596e05699df84f7ad09669c30e76190f78dd49358c0  src/ai/catalog.rs
98df3f0418c7c7d66a7ed5a281a610873b7dbc574d2da93b2b49d315fe4af48d  tests/catalog.rs
31e75753ea9aa6bc59d174bc3bb129a77cec930b7284849cd7ab8e9901fcd84f  examples/select_model.rs
268f3fca1556d897450a1d10a37125a85d44b5aef7490394b31ed0900c286fdd  /tmp/ls-ai-01-run.log
```

DeepSeek 指出 FromStr、选择字符集和排序未兑现，要求测试完整身份恢复时不能改道。采纳。Codex 确认 44 项现有 ID 满足候选规则；原型主动倒序输入后排序，补严格解析、精确 get、错误展示和往返测试，4 项通过。自定义声明约束在正式实现前单列。第一轮尚未进入白盒。

Kimi 初次请求超时，不能据此判定通过。再次对修订后的设计、原型和测试进行独立评审。自评确认 Display/FromStr、稳定顺序和跨快照精确查找有实际断言。外部声明解析和价格仍留待正式实现。

## AI01-D2 送审清单（SHA-256）

```text
0bf9834aa8079715c75fddd9cc5b97929d95731cd64a9854a052982836ad6b7e  docs/proposals/ai-catalog.md
1eb417bffc8951938d73f1668978c1cb9877541a06ac6a56c49cf0881a416d47  src/ai/catalog.rs
214fd88550f88ad9e2a4951089bdf758002f890ab3589df1fa1f9023a9bef560  tests/catalog.rs
9291655eb9f70df8c12fce3d954e857a901413726b97f54c269f77a8248a8beb  examples/select_model.rs
2006147cc8edff151c5be1e9f1d0b03f6dae0ae3ab6c67bd625e61f5b770f1b2  /tmp/ls-ai-01-recheck.log
```

## 设计结论

DeepSeek 与 Kimi 均确认修订版无本阶段阻断。Codex 同意进入白盒。正式实现要保证所有入口排序和身份校验一致，测试删除端点后不可改道、大小写敏感、重复声明与来源隔离。采纳稳定协议名称、示例成功路径与可诊断的失败。按工具链兼容性确定最低版本，不从单个标准库方法推断工程所需版本。

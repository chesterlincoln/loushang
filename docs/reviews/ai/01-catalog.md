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

## 实现自评

- 产品、外部使用者。选择和扩展示例已实际运行，原始目录不受追加影响。目录只描述已知能力，不能替代协议与在线验证。
- 架构与 Rust。不可变快照、明确凭证来源、精确身份和加载失败边界符合目标。静态源数据以 `d4ada1d11:data/models.json` 为准。外部输入单独解析，不能设置隐式环境凭证。底层 HTTP 仍须在调用节点落实来源检查、禁重定向等规则。
- 测试。定向 Clippy、10 项测试及两个示例通过。测试直接对照内置目录的每项身份、地址、协议、名称、窗口、工具、币种和推理默认值。尚未以此证明线上模型服务或协议适配。

## AI01-I 送审清单（SHA-256）

```text
0bf9834aa8079715c75fddd9cc5b97929d95731cd64a9854a052982836ad6b7e  docs/proposals/ai-catalog.md
87cbca735244cc7d650751c5e5dc892b10d9ecbf679d77a00f0c41079f68bc75  Cargo.toml
008a26c9896c413d1457552e8fafe74d9ac314ddffeb94ea49736d0128f8cadb  src/ai/mod.rs
4ea36b05a1bed97df1292dd5d890b4d29f5503058cf9c5a7c7859aad46e25971  src/ai/catalog.rs
9318af6599e2a70aad7b211f8602a86ac502b6d6f4f9957d8efaff3fe3f745b8  src/ai/catalog/load.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
a5279f766af3c614809bc8f70ed6b9eeb744ea0a3f027f2e3776256843f8f355  tests/catalog.rs
8930255371ad3fde47234bafecb23a13abdbf8607db1ec97be69458796aa6b08  examples/select_model.rs
edc348d0d83daf5b21095bc40a59922004ebc6f450fa47c5a4090d298b0ef2ba  examples/extend_catalog.rs
67ccfdcfde922f411c9f4effe57843eac2eb5472992f788e3bff20b37dff715a  /tmp/ls-cat-impl.log
```

DeepSeek 要求补充可核对的完整目录投影及字段、失败原子性反例。Kimi 超时，首份实现评审未通过。Codex 增补全量比对，按快照 44 条逐一核对功能、默认值、凭证来源、各项价格、头和协议覆盖，新增重复项、空目录、无效能力、协议参数越界的检查。定向复验 11 项公开测试、2 项内部测试、两个示例和 Clippy 均通过。按职责分别送审，合并后再判定节点。

## AI01-I2a 送审清单（SHA-256）

```text
37d526eb66a780e29ee2ecfa03050e8c9035bbc499980b566cd495dc3777ba48  src/ai/catalog.rs
1195e02d2ed138c6290ce8b2a6fe7f8b40ec4e2a774cddc09eb081ac523f15ed  src/ai/catalog/load.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
8930255371ad3fde47234bafecb23a13abdbf8607db1ec97be69458796aa6b08  examples/select_model.rs
edc348d0d83daf5b21095bc40a59922004ebc6f450fa47c5a4090d298b0ef2ba  examples/extend_catalog.rs
```

## AI01-I2b 送审清单（SHA-256）

```text
d6a69135d50253a09659ba5707d8a2cf3c1a28c4c681bd33d10eae9c140e0153  src/ai/catalog/audit.rs
f52929a4e81c50ddd8da8c0da4889d28a8ca371cf857ccd6116771adeed0fc16  tests/catalog.rs
b7d7bd79b7c342ce0d78cb5f68242244b3f030eaf101a3c9e160d3ad6c6cff87  /tmp/ls-cat-review.log
7069dd92ceaa86d9b1e5e9fa8ee2de39366423729c7db48a13e4e9aab0d7fd52  /tmp/ls-cat-index.txt
```

## 实现结论

AI01-I2a 和 I2b 的代码提交为 `c02de7383`。DeepSeek 确认排序、不可变追加、认证隔离和逐条核验有效，建议源或加载逻辑变更时重新运行全量覆盖。Kimi 复核了歧义处理、拒绝继承内置凭证、完整字段比对和负例，建议干净 CI 重跑、增加模糊输入。Codex 同意，CI 纳入固定数据一致性检查。随机模糊测试与每条路线穷举同一非法输入延期，已有逐字段正例和各类非法输入的确定性反例。三方通过 V02，范围限定为离线目录与扩展。见[正式设计](../../design/ai/01-catalog.md)。

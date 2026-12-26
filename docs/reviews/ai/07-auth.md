# AI07 · 内置认证声明

## D1 自评

基于 cb4e125c6，lane/gui 0ab5bc1c26d9。Codex 先用隔离目录复现端点覆盖模型声明，再用仅编进测试的双模型内存替身确认声明查询 API 无需变化。三项测试与默认、指定模型两次示例均通过。公开示例区分变量顺序、宿主令牌、显式凭证，查询不访问密钥。采用整份选择且拒绝无效下层数据，可避免混合不同来源的凭证。模型可与同端点的兄弟采用不同方案，协议名不能单独决定凭证头。自评同意此范围的黑盒设计。原型依赖已有目录作固定元数据，不能证明真实解码正确。正式阶段必须复跑原始反例、重复键及头冲突测试，独立核对固定目录。调用与授权仍待 P01.2d 与 P01.3 验证。

三方同意进入白盒。DeepSeek 要求防止空分支漏验并补取密范围验证。Kimi 明确指出原型 Value 无法发现重复键、原始用例尚未转绿，正式实现保持未通过。采纳双方对重复键、覆盖顺序、外部输入、头、环境与相等性验证的要求。示例明确只查声明及宿主授权责任。送审问题和回执归档于 R2/reviews.zip 的同名目录。

```text
deepseek | 2026-12-26 01:20:47 UTC | 2026-12-26 01:21:24 UTC | returned
kimi | 2026-12-26 01:20:47 UTC | 2026-12-26 01:22:37 UTC | returned
2a0847b8d3c4bb148bf0b13c4b17f5a2085eaa399a565536d0c4c9d3d42577da  docs/baseline/ai/declarations.md
7fcd3b9526762f99ddc92f256e0ed232945e700a40e1ade266c28f283cf8d4ec  src/ai/catalog/load/auth_tests.rs
f0581a47e32a8ef6910a9eb474f52520121b117e4c18105d95b9dec56d08b8bf  examples/authentication.rs
4892d9314e6312107055e3ff8c5caaf149ce95b111632a4364a001869ebb8a15  docs/proposals/ai-auth.md
f0f17ffbe74412851b40f9c9916afc9881ee68f1e38d5bd2841d32568ee66b91  src/ai/catalog/load.rs
e522e903e47ca0c794810ba0c0572d1e8a2376dd175d8ddd9dea0b7c63b92297  request.txt
915104bce9f25939ea1e38a0d0080a35635a5a6a8d7bc4b106807e3a42d667da  deepseek.md
fc2c5df7061aa6c52336a9b158c462ab874677aa348676e673212278996d2bb1  kimi.md
e41211fa220e24de7268ee86062e4ec12762046d82d94174204f64a5dc942952  results.txt
a9bed5cca66d2968633412a5c79429b45c490450817c4ebde16a0822c32a22e0  patch.diff
614a7d9720457cd131e4932434c273aaab4ea9a0f40a4039ffe4bee52e74d2d3  auth_origin.rs
e332188c411b80fe2f32142134be9d65241b1d8c6a0262a6051f46ebc749c977  red.log
```

## I1 自评

基于 cb4e125c6。正式代码仅从编译时内置快照进入 trusted，凭证按层验证后选取，重复键与被覆盖的无效声明均拒绝。Codex 复核空分支并发现静态头检查也要提前，在模型循环前增加端点校验，补了空模型且主头冲突的反例。只用合成变量的独立子进程实测被覆盖后不向上层取密、相同身份改变认证时值不等。原隔离目录先比对两个输入文件摘要不变，仅替换 src/ai/catalog 后重跑 cargo test --frozen --test auth_origin，原反例转绿。

sh scripts/check-ai.sh 的格式、Clippy、100 项测试与 9 个示例入口全部通过，另指定模型运行 authentication。模型目录与上游文件 SHA-256 均为 f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247。认证变量名仅作离线说明，示例未外发。自评通过 AI07。当前 launcher.rs 仍只接受内置 API Key 流程，OAuth 及外部来源的实际配置和重新授权须在 P07 与四端验收。

I1 已获三方明确通过。DeepSeek 确认主头、动态映射、空分支、相等与环境隔离满足契约。Kimi 确认该版原始反例已修复、44 项样本保持原行为、三类说明与程序一致。双方均未提出新阻断。结论仅覆盖认证声明与离线查询，不能替代其余字段审查、P01.2d 真实调用或 P01.3 授权切换。提交前逐项核对送审文件及跟踪文件差异摘要。

```text
deepseek | 2026-12-26 01:24:23 UTC | 2026-12-26 01:25:34 UTC | returned
kimi | 2026-12-26 01:24:23 UTC | 2026-12-26 01:27:55 UTC | returned
2a0847b8d3c4bb148bf0b13c4b17f5a2085eaa399a565536d0c4c9d3d42577da  docs/baseline/ai/declarations.md
0069f0720942484d9da1add282f5a8295b347ea10feff50a7b8e08aafca5cb91  src/ai/catalog/load/auth_tests.rs
d54ca3c004cfac28757889ade6772328eef7c49b4ca5a6c52413efc75ac4ba04  examples/authentication.rs
7b8182b36cfae030dd4ca7fe88016f71802e2ba8a80a25b055d4fca07018146a  docs/design/ai/07-auth.md
044f8a93c4e29543465e67fe69929e98f378f343a89366e865e42eb652f71856  src/ai/catalog/load.rs
edaab640623bf2309999b460dcf79344d164c7beda21f1a741cc7b9de6a68b66  src/ai/catalog/audit.rs
17e6c0f77b2a069f2f348dbbdf05902fbdf5ab481ffc37f8eb9269d511e467b8  scripts/check-ai.sh
cb35f58fe2bfe7dadab0bc6eec685721ff00d7057ff32cb2a0786c0a7cb8e8f5  request.txt
d38f52b259219e45e1c18204ffab2efc71d0689d604a15fcb90341b0d480c25e  deepseek.md
bd62c4f24f99269395b042d45a4b5e9c4ec4197ea2c1aa667ccfdbe685e2195a  kimi.md
7a964ef802f528cbdc4f23ab1a2352f9dbad87a898d55ad1f46ae30ade8d2588  results.txt
83eb61652be7d28342187bf922694fbefac3435b951451819f50cd731987f745  patch.diff
76f2bd763dbe9db14a8a54c2a4c761124b14e8a661c009cd1337eb588ad71a83  paths.txt
09d123cd99342d5814fa2ed11d168b4da0e92842a1184879c33bdfc34ecd0566  summary.txt
37af7c5cac0983d53759c5c29723b1598c0874489078527074d7eeb8a4c9024c  integration.log
```

# AI21 · Responses 入站协议

[依据与五个反例](../../baseline/ai/responses.md) · [设计](../../proposals/ai-responses.md) · P01.2d

## 设计 D1

基准 6f53bbf71。Codex 自评通过。完整和流式采用共同终态核对，避免替换已显示的目标与意外漏答，厂商字段保留在内部。按索引和 ID 验证冗余数据，拒绝顺序相悖或带错误的回执。严格 Clippy 首次提出可合并嵌套条件，已拆出局部键，避免在条件判断中替换已有块。未知输出不再默许。隔离工程严格 Clippy、111 项含 13 个新回环协议测试通过，示例展示三种结局，单独验证仅有身份即断线时不重发。未验证外部服务。正式实现需补检查真实取消、完整响应失败与同一工具的整流一致性。证据目录 R2/AI21 和 AI21-D1。

```text
# AI21-D1 · 独立评审 A（Codex /root/ai21_d1_a）
UTC 开始 2026-12-26T03:28:27Z，完成 2026-12-26T03:28:50Z
# AI21-D1 独立评审 B · Codex /root/ai21_d1_b
UTC 开始 2026-12-26T03:28:31Z，完成 2026-12-26T03:28:55Z
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
9e9948569c02567836a4eca3ff45ea82de20e5d17c0b614c4e9452bf187877ab  docs/proposals/ai-responses.md
636cd089ddb72819914fb089d9342d092468feded08c3ee19152ea51a47c0c86  request.txt
74db74070468075e5318410a77d2ff36df4fa4bb9fd9ec49aee60b2aef317bce  agent-a.md
a11ed4b1ec01422a14c680ccd25b89383018f4cf81385132f303097571abd5f3  agent-b.md
ff672ca2da334e3391e21e0fafc85118977cc7140895caf17da609df15aa625b  results.txt
a9c08abeb56418cff3f5b28c034396211cf0228366173113812b9bb716459916  patch.diff
22b4512dce3973ea8ad530ea83b2e44a0804cddf31ea1cf080c8b640d365d255  isolated.sha256
e374fc5a189f40e37a17857d993cda7b74c4d964716a8c15149cad16138bdb15  prototype.rs
900e5753004217ccd5f50b8b4e490710e3c8f4c527d37749685da091e0bec6bc  more.rs
9e9948569c02567836a4eca3ff45ea82de20e5d17c0b614c4e9452bf187877ab  proposal.md
d93638f8e5ce7491808ec2a1a4f317cb0e7de3977c328aaf878aca0acacc2069  intermediate.log
6b7fd4e7a82a7f6cb0e22e610d685cf03a27b7ab030297a6a4321ab9ebd01b9b  more.log
39b3c5a4d6ce890d59efd2d2dc052c77adbd01f9d452de850a7d36fe2c031d18  before.log
4eb0b612c9882aee394cf75effad7ce98f7470343b0ebdfd1b6f9be7768477a1  ../AI21/before.rs
e559bbee3852a263c17ea1b953b10186047957ea3965feeef466aebe1c74606b  ../AI21/red.log
```

A、B 分别否决，同版摘要及校验词一致。采纳进度帧忽略拒答和参数、重复开启内容块、以完成状态开启条目三组阻断。Codex 用原型独立跑出 4 项失败，保留 AI21-D2 的 negative.rs 与 red.log。设计回退，明确进度仅承载元数据。另采纳标明结构化截断及用量不代表成功。

## 设计 D2

基准 6f53bbf71。Codex 自评通过。明确元数据和输出的互斥关系，开始状态不可已完成，重开同一内容块被拒绝。新增回环用例覆盖缺省、空数组、非空和畸形进度快照，区分允许的助手与其他角色，拒绝串入的内部错误。已确认四项失败转绿，严格 Clippy、116 项测试和公开示例通过。兼容仅声明受支持的协议子集。结构化截断由 SDK 统一判定。

```text
# AI21-D2 独立评审 A（Codex，/root/ai21_d2_a）
UTC 开始 2026-12-26T03:29:52Z，完成 2026-12-26T03:30:20Z
# AI21-D2 独立评审 B（Codex，/root/ai21_d2_b）
开始 UTC 2026-12-26T03:29:55Z，完成 UTC 2026-12-26T03:30:19Z
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
ec296afe398eaa3837e15ab83720ab9a936408eebc5736f82db32c0584a7702c  docs/proposals/ai-responses.md
7b09906186487189c82857f05f2034324c3cae6e9ffc0fe587c1c1597ccd38f1  request.txt
dae1e995634fbada1ca4e3daae2d0382acc23224b3558782640d989db46d072d  agent-a.md
c354f4d870ba560f25b2724d37ab4db19d78b8b5ed95cf93f2b57b6078a83fac  agent-b.md
427114d67648094adbc238670ebbd55a3df4fc4173c5b45ca97f599c05d70bef  results.txt
a9c08abeb56418cff3f5b28c034396211cf0228366173113812b9bb716459916  patch.diff
5ec821b5629e0f8366f44a6d950d4175cecf77a74e37ce7c9cbe22e3b59b55ea  isolated.sha256
425302718e0e25adf2a8455fc466ba16d5dc361f7a77a7b966875fb427ef0a73  prototype.rs
1dcd44ae57944c3e827fb2ebdf441dae121eaf980c4675de0ea8b6af66f339ee  more.rs
ec296afe398eaa3837e15ab83720ab9a936408eebc5736f82db32c0584a7702c  proposal.md
fd3d1bf9bb513dfb39526a45bcad651e4ddda97068acff06750c2fea61c1d158  red.log
c50802cdbeaf347793ebbfeb2e14875a2a9bb58c9bad39f597b057a2a29dacf4  negative.rs
```

A 和 B 均否决。逐项核实后采纳，内容块应直接检查拒答和错误，明确条目状态须记到每个索引。两项原型反例均已复现，见 AI21-D3/negative.rs 和 red.log。补正向混合结束、反向改写与流式块断言。使用示例强调只有终态成功且 ToolUse 才可将完整提案交给审批。

## 设计 D3

基准 6f53bbf71。Codex 自评通过。按单项持有明确终态，保留全局截断下的混合状态。统一读取增量及快照中的文字块，并先检查拒答和错误。含 20 项新协议测试在内共 118 项通过，前轮阻断反例修复后均通过，示例和严格 Clippy 通过。完整回复与增量回执之间没有跨请求继承。示例仅用于模拟归一后的结果，不代替协议回环和最终真实调用。

```text
任务 /root/ai21_d3_a · AI21-D3 独立评审 A（Codex agent）
UTC 开始 2026-12-26T03:31:22Z，完成 2026-12-26T03:31:47Z
# AI21-D3 · 独立评审 B（/root/ai21_d3_b）
UTC 开始 2026-12-26T03:31:27Z
UTC 完成 2026-12-26T03:31:52Z
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
cc41326f75dd5ef9f82beb5224ac7b5c9ef11d2da3511724794d5da21ec7de35  docs/proposals/ai-responses.md
534b9d32301d545ef2dcc0cdf98e2b0dc90aa4c95350c2fa46f0a4dbd62bb2e6  request.txt
46098e9e1f654b757b9ba2fd66e53335151c4308d49a4f7315961dc7d7fc7867  agent-a.md
293411ed82b289021b64114b1868f3fbe77021bf0d06efdd8802ed2888dc3816  agent-b.md
13caa5cdbb26df5d9b0e84de7c375f28948d5389e583af87527b8c220cf6694e  results.txt
a9c08abeb56418cff3f5b28c034396211cf0228366173113812b9bb716459916  patch.diff
e5a1e93d760549a2acf4fb76984121f1406b99901cc9e44dbd07c3ab605a62fa  isolated.sha256
3ad2b3b5a39986b820b667b47139be8333e9c1be2654076fa624978f9e3f18d0  prototype.rs
2aa0e67e90bf587ffeb124235585d8c4ab9c240b14eea3aeb667bd7ccd2d2779  more.rs
cc41326f75dd5ef9f82beb5224ac7b5c9ef11d2da3511724794d5da21ec7de35  proposal.md
8fd1e850647e6913bbc6b175c420cd172bb3850b709a75ee0fa5f6e0d9300215  red.log
2aa0e67e90bf587ffeb124235585d8c4ab9c240b14eea3aeb667bd7ccd2d2779  negative.rs
```

D3 未通过。A、B 共同发现错置的 content 可在工具项隐藏拒答，A 另发现简版文字被再次绑定的问题。Codex 同意，并扩展验证到事件、响应、消息、内容块。原型 3 项失败已留存。采纳示例展示合法提案交给审批的建议。

## 设计 D4

基准 6f53bbf71。Codex 自评通过。以协议结构检查合法字段所在层，不检查工具参数内部是否有业务字段同名。无索引文字与带索引增量按通道互斥，归属只能绑定一次。此前三项反例已复验通过。严格 Clippy 提醒的嵌套条件已经合并，121 项测试通过。公开示例新增完整工具提案与审批分支，四个结局均实跑。

```text
# AI21-D4 独立设计评审 A（Codex agent /root/ai21_d4_a）
开始 UTC 2026-12-26T03:33:08Z
完成 UTC 2026-12-26T03:33:31Z
# AI21-D4 独立评审 B · /root/ai21_d4_b
UTC 开始 2026-12-26 03:33:12
UTC 完成 2026-12-26 03:33:34
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
2b39d9e927739759756f1080546d79673f90666d24eef506f23a8b89e1fd2f51  docs/proposals/ai-responses.md
6b02a217e46a85acf102a797ed43fd418f237c1a0c372299097581a0827ebf28  request.txt
f509a72fbd83c1497987ca6ba10ae836561f2354edaba001913cc9c1642b1e99  agent-a.md
2649b80f080bb14b451830626d3b4e56b5ca65c005c4662977a7cac770d54d45  agent-b.md
d76a2551b07b7cf01196c38eff293f2cf8c9d970360ef40257e8c1043b163438  results.txt
a9c08abeb56418cff3f5b28c034396211cf0228366173113812b9bb716459916  patch.diff
ff6ca5ff891e4b705ca5446f8dba235046139bd9c758904e389ee53881c46fc7  isolated.sha256
0e30977bb47863616c2eb12216d7bf2aec3141be316978bc27eaf358923f39e8  prototype.rs
2033093679383dcb859847a04687a1840140c59494e62ebaf0df0e164832e7eb  more.rs
2b39d9e927739759756f1080546d79673f90666d24eef506f23a8b89e1fd2f51  proposal.md
c46c853754023765a644c84e23727340114dcaf713166186f039cb6731122462  red.log
2033093679383dcb859847a04687a1840140c59494e62ebaf0df0e164832e7eb  negative.rs
bd7ffbd489056b4f749162bea7fe911423b76294a03aad8817e4a8b16de13fb2  failed.log
```

D4 两名评审均指出，多个空条目与简版增量可以形成多重归属。B 另指出单项结束内容为空、缺少终帧 output 的反例。采纳。Codex 复现两个空消息后仍成功的情况，补齐三个通道各五个负例和三个正常对照，保留 D5 的原失败。D5 改为终态检查所有同类条目和绑定，不依赖是否携带最终数组。

## 设计 D5

基准 6f53bbf71。Codex 自评通过。完整与流式的协议入口保持独立，归属约束现在统一在装配确认前复核。未绑定或多个同类候选导致的归属不明确直接失败，纯简版兼容。三个通道各五组反例及三组成功对照均已进回环测试。隔离工程严格 Clippy、122 项测试与公开示例通过。

```text
# AI21-D5 独立评审 A · /root/ai21_d5_a
UTC 开始 2026-12-26T03:34:26Z，完成 2026-12-26T03:34:51Z。
# AI21-D5 独立评审 B · /root/ai21_d5_b
UTC 开始 2026-12-26T03:34:30Z，完成 2026-12-26T03:34:55Z
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
7f19252a002793e2561448ca400d0e2279f3b14153b4ed376db146c5c8a49ea1  docs/proposals/ai-responses.md
586b061fac9ed5a253e2ece408d8e6429cc93dd310fb435bf039f7e6135874e2  request.txt
932025f138c623ed929b077a44e61e0ffda951604533c2923f4b02135d297e10  agent-a.md
8ba287645bb061c5b4f2264dd2cbcbb90252296efe444fb06434b771cf9f01f1  agent-b.md
22a59ed98e6340fd782ac88d969042ff4a42746b4c92bb18012f3486ebf11702  results.txt
a9c08abeb56418cff3f5b28c034396211cf0228366173113812b9bb716459916  patch.diff
4b6ed546c1cf9792e3d91612063db88a4b7764f54ac79eac4b6d075b083964b2  isolated.sha256
111f1ef6f9d0634a312365adadc1f835e7fdce004565ddecaab7d41d0ec26922  prototype.rs
a76a840bb0082255bc5b75f5ba71b3d9a6837b2af545d39d13f8db4d152040d2  more.rs
7f19252a002793e2561448ca400d0e2279f3b14153b4ed376db146c5c8a49ea1  proposal.md
a1fb44e22f1971cccde2c7307f92e7d6f8f8dc8177b8c953e4ed3d2b8eed9ec0  red.log
a76a840bb0082255bc5b75f5ba71b3d9a6837b2af545d39d13f8db4d152040d2  negative.rs
```

两名新 agent 同版确认通过，核对 SHA-256 和校验词一致，Codex 复核通过。采纳补测绑定后新开空项、无 output 的截断终帧以及正常截断对照。验收范围为局部协议，保留上层和真实厂商验证。

## 实现 I1

基准 6f53bbf71。Codex 自评通过。正式实现沿用核对过的 D5 源码，并补充省略数组的截断、同一工具的完整与流式结果对照、业务参数同名、完整回复的内嵌错误及截断。真实回环套接字取消继续通过。文档标明遗留兼容边界与审批前提。格式、严格 Clippy、AI 库、Agent 与相关调用目标合计 152 项测试通过，response_receipt 示例实际运行通过。无外部服务。

```text
# AI21-I1 · /root/ai21_i1_a · Codex 独立评审 A
开始 UTC 2026-12-26T03:36:00Z
完成 UTC 2026-12-26T03:36:32Z
# AI21-I1 · /root/ai21_i1_b · 独立评审 B
开始 2026-12-26 03:36:04 UTC
完成 2026-12-26 03:36:31 UTC
4fe0e980e9b7f69c4848abaf3a3ff5274134a80b6232842f7456f480d3081566  src/ai/http/decode.rs
4bc8f622e46fa441c84b679fa61fb3930472dc065d72d56033fec860caf93f0e  src/ai/http/tests.rs
111f1ef6f9d0634a312365adadc1f835e7fdce004565ddecaab7d41d0ec26922  src/ai/http/decode/responses.rs
3dbdd19a504b679e1cdf9417c6ca90b1bb3b7e18901bcf57e46dc0983925f6b4  src/ai/http/tests/responses.rs
c256cbdb838c681dab04c4ec57a00319c0255891eed5c1f3407d1cadf2e9aba7  tests/response_receipt.rs
e2ebf84eee11999fa2140024bba49bbd4351c1a1994d6d4a40472ccac6b92cd7  examples/response_receipt.rs
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
7f19252a002793e2561448ca400d0e2279f3b14153b4ed376db146c5c8a49ea1  docs/proposals/ai-responses.md
d1f086044b8bc5c0d71944cd26e9f1561ce680d9e4842acaf05498ef8bb9d9f0  docs/design/ai/21-responses.md
2d1d5d86abe34c7a59ee3f6712c5d6bb471b1db9c45f7181886eae5e5f22404a  docs/design/ai/README.md
8f4263eb25c784ef74ab1cf817e8540e18336b6dbe486905366ec7182f292ce5  scripts/check-ai.sh
7fb2c962b4558ce2a52afd43556bd94614974a8fd60f286125fb35c407dfe9d0  request.txt
207863930661d6bd783834afbcb75f1bdc2d3cff88478deddc82978f15b2baa6  agent-a.md
64a70defe6881975c8ac8a3f6b9c819fac6dc3c07926b3f6b6a9de828e62430b  agent-b.md
f73161147ab440273df2960b7a1c027071095cb0ba06ae73d4937288b80ff3c0  results.txt
bf9b2b2e497eb201927569a8a13b8fa8d1ab0ba663e7b9a2bb76cf8d7119ae31  patch.diff
f73161147ab440273df2960b7a1c027071095cb0ba06ae73d4937288b80ff3c0  module.log
```

A 通过并建议验证首次只发工具结束、参数空白差异和中间状态解释。B 否决，指出无索引推理先于摘要时被误判为冲突。Codex 复现 Protocol，否决 I1。修订顺序判断涉及关键确认路径，回退设计。保留所有原有测试，加入两种终态、两种推理次序、绑定后冲突和 A 的两项场景。元数据不承诺调度次序。

## 设计 D6

基准 6f53bbf71。Codex 自评通过。先按所有候选确认归属，再仅针对有同类索引的通道比较顺序。纯简版按实际增量顺序合入。回环复现和修复验证覆盖反序、交错、无索引截断用量与绑定后不一致。严格 Clippy、127 项测试与四结局示例通过。

```text
# AI21-D6 设计独立评审 A · /root/ai21_d6_a
UTC 开始 2026-12-26T03:37:21Z
UTC 完成 2026-12-26T03:37:45Z
# AI21-D6 独立评审 B（Codex /root/ai21_d6_b）
UTC 开始 2026-12-26T03:37:28Z
UTC 完成 2026-12-26T03:37:58Z
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
0ecc46bf834b99441d6d36a88ef80c1a862cfabc25276e55f1d9a31d954eed6a  docs/proposals/ai-responses.md
5877de94e41d55a499ebee60bd69f10858428d8c96bccdbedd18da35c2adbbbb  request.txt
916fcd68a0e5921b032df76493eec0f8e46d924776907503cb855e51529e3df9  agent-a.md
04a0b4f1d310b1e054242b5e79d1513dbe1cacdf2b58cd1dfcd0c673832d053a  agent-b.md
14dd321da0114b0fae96136ee8dd7128816493d944d14135dd3d1e0a5ef813d9  results.txt
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855  patch.diff
a2627e4cc85ed3f2bc3b35d22e2fd1eefd7f206029fc98434bae739bfa806026  isolated.sha256
269dcf142ce69312ec9f02af9e63f09e6c666c209321b3aa0ab286d1aa9eef5f  prototype.rs
205016eb554e48f9420042cab705a2d7f47344361bfcdd5dce9f364230bd8d6b  more.rs
0ecc46bf834b99441d6d36a88ef80c1a862cfabc25276e55f1d9a31d954eed6a  proposal.md
3947a0334f8ab3b78ee352f11919ae735d27e799f07dd140c886a6f97cbcd63e  red.log
205016eb554e48f9420042cab705a2d7f47344361bfcdd5dce9f364230bd8d6b  negative.rs
```

D6 两份回执均完整通过，Codex 确认通过。采纳匹配快照双通道绑定与两种非终态交替出现的建议。逻辑只在同类条目都不存在时跳过重排核对，终态身份和绑定检查继续生效。

## 实现 I2

基准 6f53bbf71。Codex 自评通过。应用 D6 顺序核对，复用同一组测试并补充同项双通道绑定和元数据交替测试。两类合法次序在简版按到达顺序保存，若有对应索引则必须与还原次序一致。使用文档注明约束。格式、严格 Clippy、AI 库、Agent 与相关调用目标合计 155 项测试通过，response_receipt 示例实际运行通过。无外部服务。

```text
# AI21-I2 · /root/ai21_i2_a · Codex 独立评审 A
UTC 开始 2026-12-26T03:38:50Z
UTC 完成 2026-12-26T03:39:17Z
# AI21-I2 · Codex 独立评审 B（/root/ai21_i2_b）
4fe0e980e9b7f69c4848abaf3a3ff5274134a80b6232842f7456f480d3081566  src/ai/http/decode.rs
4bc8f622e46fa441c84b679fa61fb3930472dc065d72d56033fec860caf93f0e  src/ai/http/tests.rs
269dcf142ce69312ec9f02af9e63f09e6c666c209321b3aa0ab286d1aa9eef5f  src/ai/http/decode/responses.rs
b26c3b73997201a01eedb5f5f2cafaa2c04c36631ab55b86d550251da4108f7d  src/ai/http/tests/responses.rs
c256cbdb838c681dab04c4ec57a00319c0255891eed5c1f3407d1cadf2e9aba7  tests/response_receipt.rs
e2ebf84eee11999fa2140024bba49bbd4351c1a1994d6d4a40472ccac6b92cd7  examples/response_receipt.rs
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
0ecc46bf834b99441d6d36a88ef80c1a862cfabc25276e55f1d9a31d954eed6a  docs/proposals/ai-responses.md
c07d8c82cba4f6f3127734ae9f48a4605a4e7a99659e92c76c8439f8b67195ae  docs/design/ai/21-responses.md
2d1d5d86abe34c7a59ee3f6712c5d6bb471b1db9c45f7181886eae5e5f22404a  docs/design/ai/README.md
8f4263eb25c784ef74ab1cf817e8540e18336b6dbe486905366ec7182f292ce5  scripts/check-ai.sh
8cdcaa3e1098f8c0d2d90446b2a6dc13692ad085d8376ff443c2ee1a110af548  request.txt
48c099183b4bf71fcf84c80fb094bcbea072242fec74b4c026f333a62bc13d9b  agent-a.md
f6c9a2f842eadb70bb34bb9ebfea9df3ee3ab2c36ba07f6cd19b1d0503ddb112  agent-b.md
2c25023fb499a43246a2f254260ca7d361ac9ddc33fe1444362903c97e8a3916  results.txt
bf9b2b2e497eb201927569a8a13b8fa8d1ab0ba663e7b9a2bb76cf8d7119ae31  patch.diff
2c25023fb499a43246a2f254260ca7d361ac9ddc33fe1444362903c97e8a3916  module.log
```

I2 的 A 通过并建议测试空文本块冲突、交代用量发布时间。B 指出 D2 约束已要求元数据不能包含未完成详情，实际只在响应层检查而遗漏事件层。Codex 复现 response.created 导致已发布身份且成功确认，采纳并判 I2 未通过。此次补齐既定结构检查，在同一实现轮次复审。补三种进度事件两层反例、显式 null 的成功对照及空文本块的两个反例。

## 实现 I3

基准 6f53bbf71。Codex 自评通过。结构约束覆盖事件外层和嵌套响应，在进度帧失败时不发布后续身份。补用量的可见性说明及已闭合空块冲突测试，三类进度帧与两层反例均复验通过。格式、严格 Clippy、AI 库、Agent 与相关调用目标合计 157 项测试通过，response_receipt 示例实际运行通过。无外部服务。

```text
# AI21-I3 独立评审 A · /root/ai21_i3_a
UTC 开始 2026-12-26T03:40:36Z，完成 2026-12-26T03:41:07Z。
# AI21-I3 独立评审 B（Codex agent /root/ai21_i3_b）
UTC 开始 2026-12-26T03:40:40Z，完成 2026-12-26T03:41:07Z
4fe0e980e9b7f69c4848abaf3a3ff5274134a80b6232842f7456f480d3081566  src/ai/http/decode.rs
4bc8f622e46fa441c84b679fa61fb3930472dc065d72d56033fec860caf93f0e  src/ai/http/tests.rs
d31a2a3e5cd8ac7efd497320000477c45e8df028ef87c25d754a84c044de448b  src/ai/http/decode/responses.rs
c0fa44b5e53a2f4c662e4a1481f6f0565bbae99291969a0ce508303239c6f09f  src/ai/http/tests/responses.rs
c256cbdb838c681dab04c4ec57a00319c0255891eed5c1f3407d1cadf2e9aba7  tests/response_receipt.rs
e2ebf84eee11999fa2140024bba49bbd4351c1a1994d6d4a40472ccac6b92cd7  examples/response_receipt.rs
9e3d6b8a1265eb47f6da39555fdeca12173b1abd3afd22661af8eb94eac87f7c  docs/baseline/ai/responses.md
0ecc46bf834b99441d6d36a88ef80c1a862cfabc25276e55f1d9a31d954eed6a  docs/proposals/ai-responses.md
f8df37ef5a3dc67ece61646faddc8ee0c9df861506e79d6366c058d8ef49be41  docs/design/ai/21-responses.md
2d1d5d86abe34c7a59ee3f6712c5d6bb471b1db9c45f7181886eae5e5f22404a  docs/design/ai/README.md
8f4263eb25c784ef74ab1cf817e8540e18336b6dbe486905366ec7182f292ce5  scripts/check-ai.sh
fa90b646cf1ea5f84c24f694a0d240ef3f2c57cb43756da501736233bbd492fd  request.txt
22f68e16a714ec6b855aa55ee466044787443b69fdf0850e548f50df42c6c329  agent-a.md
e8b7a11c5628ab0be7776cd64866bed097191f44f578a42273f4759c8b93e925  agent-b.md
641dd46862e153e971b7acf37070f32a97d6ecb3615ad71ec1e9c0c99cdc12a6  results.txt
bf9b2b2e497eb201927569a8a13b8fa8d1ab0ba663e7b9a2bb76cf8d7119ae31  patch.diff
641dd46862e153e971b7acf37070f32a97d6ecb3615ad71ec1e9c0c99cdc12a6  module.log
ae2b8594d5d96a4185e5266b91e25ec8eed37da9bc68635f8d2fff429fc5c157  red.log
c0fa44b5e53a2f4c662e4a1481f6f0565bbae99291969a0ce508303239c6f09f  negative.rs
```

I3 最终回执均已核对摘要和校验词，各方五视角明确通过。Codex 复核确认。采纳在协议集成中补测 name、call_id 以及仅外层 response_id 变更，断言未发布错误片段且不重试。已关闭 AI18 的 Responses 截断用量、AI19 的转义重名、AI20 的逆序 ID 和仅身份即断线不重发。仍须在后续真实任务复核实际服务行为。

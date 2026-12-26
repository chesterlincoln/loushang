# HM03 · 私有输入的增量归档

[上游与差距](../../baseline/harness/input-archive.md) · [公开契约](../../proposals/input-archive.md)

## HM03-D1 · 设计与原型

主仓 ef7475782 的四层独立工程，只改模块挂载并加入内存原型与消费者。/root/archive_consumer 只按公开定义另行编写示例和五项测试。初版 growth 和 verify 均在同一条重试批应小于 1 KiB 的断言失败。原因是图片本身未重存，但两侧各自重复了完整引用数组。mock 改用相邻全文复用，未改变原测试。送审版本严格检查、五项接口测试、三项发布构建增长测试和示例通过。17 批图片共 1522087 字节，单幅 Base64 为 1493336 字节。64 批文本共 897808 字节，完整逻辑输入合计 28190848 字节。以下为 R2/HM03-D1 各材料和回执。

```text
- 身份为 Codex 新建独立 agent `/root/archive_d_a`，无对话继承，未调用外部模型。
- UTC 从 2026-12-26T11:14:51Z 至 2026-12-26T11:15:51Z。卷首 Water18，卷尾 River81。卷内 Rust ef7475782，lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。
评审人为 Codex 新独立 agent `/root/archive_d_b`，未继承对话，未调用外部模型。UTC 开始于 2026-12-26 11:16:07。仅据本目录 request.txt。校验词 Water18、River81。实算全卷 109208 字节，2639 行，SHA-256 为 `fce2e98f7950e2d79f5ea4bcc0a31ae0ef2ba672e8ff1618f0857bad5980003f`。
UTC 结束于 2026-12-26 11:17:12。
19ffdd3216f9a4500f4ce309c89b57df3c70cddf8b898aa5d05f3519fde45488  docs/baseline/harness/input-archive.md
dab613f3ae51ebd5fdb8bb8103f2386edd8a1f979852b3e025e1b198017d8131  docs/proposals/input-archive.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
24d85bfef086068b19d2f7e3ccddd69d2e65558d3d515df1b4e5a982c51d5eea  docs/design/harness/18-model-input.md
c1ec4dd823a18e39bd5f66c9e2fe53ad691d3aada77ac9956c57cb25994e578b  docs/proposals/model-input.md
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
68d7450048a417aa8a3278d31d9ad1142ed3510c745a4945cdfe68b1e3778116  src/harness/model_input/encode.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
fce2e98f7950e2d79f5ea4bcc0a31ae0ef2ba672e8ff1618f0857bad5980003f  request.txt
aa87a8fc3a820e3f059a98f195d7b500ba42d1409c0e441ed4f8bc9c66904f94  agent-a.md
686f5bc12ae27b5968b8ff84af6a6b04470e18b3193d14211c743230c41fa373  agent-b.md
f7a843b89f530a00e238416880cce8b6d0b95fa8a8557c9bc9eae3dd070ea1be  results.txt
d0d53d9f27414fdcb005546517ad4f81a3d03f2e2a4f01f4e4dcab85af94e007  self.md
79721c5521578f4baa9cd7237481b13124cb2b3c1b863848c32c9f985a156ab8  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
88c32a9bd39271f61966b884d2dedd4427d0e0be41e6ea0858f017c6d582d23f  upstream.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
39d1a22246f2120f0932f399499dc9da86582329b65ddb2c1f3d8086657e5c00  pipeline.txt
96ad548dc83fd6e3b5bd596dea615775846f53133ca46bdcd95908448ebd462f  lock.txt
766b63e6adfd9285fcbe8a63eb5d837583aa20479f2cd62a2dae7f1eb822ab46  access.diff
6b055d265c6d45d7f1173559f843a92f59bb3240e18a11c142b360840dced4ba  first.rs
780cb232bdcf2e9ac52ce0e4e61e6e831446e52f6fc58aa49ddda336e04f6ff7  first-growth.txt
5879222dd836a815471eb52a37193095712a0b571e3ebe0d7192ee0b652d0132  first-verify.txt
b7b80ae582c10dc53ec3781c9a3488cf5eb2e0b729b52e18c2b4682a2ac71b66  input_alignment.rs
54e334bcea3978b08124279953678bf7e8c7074929bd14a0922d1ada674cd364  align.txt
18b1c06efc1379bf13daa8b53ffe70d2f5333b067dc9b9cd0b15dd58cb863275  unaligned.rs
e0ee2585389ee1c1eb95de3395c6504398a29ce10d425cba0f17cdc4fc232eb1  aligned.rs
029b43d731cceb6dc52638cac04cfa3ef221f4dabba16fbb55dc44ba12f9c09a  aligned.txt
```

**设计轮通过。** Codex 2026-12-26 11:14:19 UTC 起核查私有作用域、增量指标、错误边界及消费者。两名新评审均完成 Water18 至 River81 全卷和 22 块核验，无中断。A 首次扫描误含内嵌清单，修正后全量重验。两人均确认相邻尝试及独立前缀规则可行，均要求正式版拒绝超预算、错支和未确认依据，不能把增量大小推断为实际存储性能。B 提醒版本也须绑定空位置。A 建议区分两路都相同的重试与重做准备。采纳，在正式文档明确。例中分次复原是为了演示旧确认，常规查询应一次重建再读多批。

两人均指出简化引号切分的原型局限，B 的图片模拟会重复存储。独立追加六批转义引号与变长前缀反例，原始内容 888890 字节，原方案编码 11873616 字节，断言失败。保留失败版与原测试并修正 mock，复验编码 995006 字节，九项通过。修正不改变外部契约。正式轮继续检查转义边界、损坏时的工作量、索引扇出、实际容量和逐字节结果。未采纳平面引用数组与常驻展开副本作为正式方案。

## HM03-I1 · 实现与补证

[使用与内部设计](../../design/harness/19-input-archive.md) · [示例](../../../examples/input_archive.rs)

主仓以 ef7475782 为基准，包含并行开发的工作区与插件代码。独立工程基于同一提交的 ai、agent、foundation、harness 和 data。两工程共用文件逐一 cmp 相同。R2/HM03-I1 的 lock.txt 为独立 SDK 冻结锁（3efa333c），equal.txt 为共享文件与主工程冻结锁（6b79345e），两工程各用自身依赖。access.diff 比较 ef7475782 原挂载与新增 archive 导出。补证在独立工程或其副本运行，没有改动已审版本。

```text
- 实际身份为 Codex 独立 agent `/root/archive_i_a`，新上下文。开始于 2026-12-26 11:25:31 UTC，结束时间见末行。未使用外部模型，未读取卷外材料。
结束于 2026-12-26 11:26:30 UTC。
- 身份为 Codex 独立新 agent `/root/archive_i_b`，无对话继承。未调用外部模型。UTC 开始时间为 2026-12-26 11:27:19，结束时间见文末。
UTC 结束时间为 2026-12-26 11:28:13。
19ffdd3216f9a4500f4ce309c89b57df3c70cddf8b898aa5d05f3519fde45488  docs/baseline/harness/input-archive.md
dab613f3ae51ebd5fdb8bb8103f2386edd8a1f979852b3e025e1b198017d8131  docs/proposals/input-archive.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
24d85bfef086068b19d2f7e3ccddd69d2e65558d3d515df1b4e5a982c51d5eea  docs/design/harness/18-model-input.md
c1ec4dd823a18e39bd5f66c9e2fe53ad691d3aada77ac9956c57cb25994e578b  docs/proposals/model-input.md
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
68d7450048a417aa8a3278d31d9ad1142ed3510c745a4945cdfe68b1e3778116  src/harness/model_input/encode.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
c99816727988f132c30d193f48af39e5bec0e2f104a41f76f90715da3b5d01b4  docs/design/harness/19-input-archive.md
32184d05956d3c78fa02b28b2c8b86fe7a59b35825646397484bc8d4cc0a1a9d  src/harness/model_input.rs
0c4eab4ced760136dc8dbefd3d86e77425378effcbaa5761fc66d6e44ea73b42  src/harness/model_input/archive.rs
7662d092f57067808c1abecbcc825d34b0668410f3a9387b747ff6b3b54a736d  src/harness/model_input/archive/tree.rs
19bcc00431664ca1bdee53599985fc308e5b713a71d2cc77ba501601a59a1e55  src/harness/model_input/archive/wire.rs
29f12d1df363c22004accbf3a47f0f7231948e58eec65cc4464f7ca3007d123d  src/harness/model_input/archive/tests.rs
3998e7506ebfe5627f4fa8509401e3e8ec0a96e675a00f218945b702832978ba  tests/input_archive.rs
566782f4dd47c3b513c114dde6ed8f184a55434d02aef550630b1b05fa5498b6  tests/input_growth.rs
2146c243bdb4e7aa9157ab61c7372742d253c0f256f71e359ab085b589e96bb3  tests/input_alignment.rs
7d25bf3c1b2149deb3530d6ebec4033d26d900e1de19c78b6b8ec06c4027ef29  examples/input_archive.rs
23c9bffb2a4cc0214287565fb016f2eb171703a88bbc94413a751bdd00eaa8db  request.txt
61a7effac2f8e911b9a75a47a52ecf9c86f2b89c02e3e0e20cb4f26c18013e87  agent-a.md
0dae6679bdb4a3d530a0946b71d3c029053b2c450a1a336eab1ae6cc5fc7762d  agent-b.md
4fa22c901e52c5a953c995d2e5a356acb86249d3080e6956570f9118ed1000f4  results.txt
faa172e9a96721060372d388aa12150ae0f6bac69a264e696f95627d22fffbb8  self.md
6e808a31f5339ea47d7689c2e17b3721ed86117577921cdfd300bb8d618db1db  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
88c32a9bd39271f61966b884d2dedd4427d0e0be41e6ea0858f017c6d582d23f  upstream.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
39d1a22246f2120f0932f399499dc9da86582329b65ddb2c1f3d8086657e5c00  pipeline.txt
96ad548dc83fd6e3b5bd596dea615775846f53133ca46bdcd95908448ebd462f  lock.txt
766b63e6adfd9285fcbe8a63eb5d837583aa20479f2cd62a2dae7f1eb822ab46  access.diff
eb02c042675e30edcdfa6378011db528aaefa88a4ce23f05c1360b3e17fc2b7b  equal.txt
d5810fe6cea2377e3452687aa5aa8d03809ad96ddc0c703c67c754d517ff6a47  main.txt
66184e65faccb02219cc2ba058f61103484ad50366a7fda53f0e34bb0093b305  capacity.txt
03d4fc92d09f81016af3c5b310bb471bb0319c6ed3d973f3eeea7552ccaeaeea  sequence.rs
a251437da07e3570c1cd64d4a9f785410a2bc0ada19f360a3975452476520a96  sequence.txt
dd022e5f2d3eea80007843e19c0d0c46c54adb477dd4bf85efd3085c5b1a47f2  verify_refs.rs
444435be74031de5f242543a5e811caa76c667968485dc65f7a84ff12724ca9c  added.txt
```

**实现轮通过。** Codex 从 2026-12-26 11:24:12 UTC 核查原路径独立确认、逆序取回、相邻重试和资源边界。两名新评审分别读完 Water18 至 River81 的 31 项并核验，未中断。A 和 B 均确认按版本绑定来源、原字节链和两路根，展开检查、严格顺序与重编比较互补。示例使用受控历史和独立确认，缺失或未知终局必须保留待核实。两位对锁文件的标注建议已在本节落实。

- 首次严格 Clippy 提示两处定长分块应使用 as_chunks_mut，修正后重新严格检查。独立 14 项、主仓 31 项通过，含同一 10 项外部测试、4 项内部测试，主仓另加 HM02 的 17 项。两工程均运行示例。17 批图片共 1513475 字节，转义反例六批共 993847 字节。64 批长文本和 96 批短追加分别 887093 与 1018168 字节。重建逐字节相同。
- A 建议复验多次尝试顺序的独立约束。sequence.rs 把第二次尝试改成第三次，校准新外层确认后仍按 Corrupt 拒绝。B 指出部分孤块同时触发多项拒绝条件。verify_refs.rs 在独立副本直接测试引用校验，覆盖自引、未来、错层、越深、残缺、扇出 32 与 33，未进入重编兜底。两项补证通过。
- capacity 进程按次追加 16 MiB 合成内容。重复时 127 批展开 2130758629 字节，第 128 批超过 2 GiB。内容逐块不同时 15 批编码 251772426 字节，第 16 批超过 256 MiB。两者均保留原可读位置，完整重建分别约 6.05 秒与 1.11 秒。追加中位约 29 与 51 毫秒，不含投影、I/O 和授权。两个路径副本同在时后一进程峰值约 550 MiB。采纳 B 的调度建议，实际并发预算须计入解码、原件和重建副本。

下一步在本机单写者保管中验证确认失败、旧位置核对与最新写者区分。未验收磁盘提交、权限撤销、会话分支、终局对账、真实服务及界面。

# M01 · 方法定义与候选计划评审

[现状与缺口](../../baseline/method/definition.md) · [黑盒提案](../../proposals/method-definition.md) · [逐包台账](../README.md)

## M01-D1 · 设计轮通过

Rust `9f7224d65e79c4e0c3716e5434b2996939538f27`，上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。具体材料路径与适用条款见基线和 scope.txt。证据目录为本次工作区外 `R2/M01-D1/`。request.txt 包含完整 11 块正文、输入清单和五视角问题，自评另存。文件校验已通过。

2026-12-26 04:48 UTC，独立的 prototype 工程使用 Linux x86_64、Rust 1.100.1，离线格式检查、全目标检查、严格 Clippy 和 12 项公开契约测试全部通过。method_definition 演示缺少证据检查能力的拒绝与重新准备，method_revision 演示保留旧候选并将测试提前。两例实际运行成功，脱敏命令与退出码见 results.txt。不含主工程实现和真实产品接入。

Codex（`/root/method_author`）独立自评通过，详见 self.md。B 和 C 均有方法准备入口。以严格依赖链和角色内的条件与证据配对拒绝不成立的候选。计划独立持有完整定义，来源、执行时权限和实际检查者仍需产品核实。送审前修正示例的支持声明来源，避免方法代替产品自行宣告支持。实现轮补验满规模、图顺序和更多输入边界。

Codex 集成自评通过，两名新建 Codex agent 对同版 request.txt 核验首尾校验词、1239 行和全部 11 块摘要，均从五视角明确通过，无阻断、遗漏或中断。两位仅核对运行记录，未另行运行。未调用 DeepSeek 或 Kimi。M01-D1 设计轮通过。P04.2 本地资源、P05.1 批次调整、P05.2 受理与事实、P06 检查执行和跨端恢复均待联调。

### 材料 SHA-256

```text
9be35d6bc8e997151393437cdec3be60dddabffad443795f07f08b34c6ea8aee  request.txt
9afa680353b8c2ba5d7926f80328114b542f7763c232eaba125e197481199d2b  files.sha256
fb63b5136f6946f10bad01043d87a9110d0008548c4fefa8c5e0f850d19cc33e  self.md
129ccc17398a042d8431034ea733b1be5665c78d46016adc0ec96b37514662b6  scope.txt
41a07efb6999f275faa75d96ea4ed532eefc3179296719cee842b0254b32c923  docs/baseline/method/definition.md
132ed70cdcc1d941f89ac8d16d93ab38e6f8bf508da4fe5096a19490ec530605  docs/proposals/method-definition.md
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  prototype/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  prototype/Cargo.lock
47ef3a7c5b09af31a0eb5d36c25951361b7abc80f13b6314d3430cb7c06cbb44  prototype/src/lib.rs
ed8819080d825b78720953e0ca4ed44731eb8c6424247ac5c39ede4fe1e047ce  prototype/src/method.rs
6436d5549e6b4979ae2563dae8f77107c6708a75d0d7662f65c02ad50f481440  prototype/tests/method_definition.rs
a7d16c3ec1d97a35d8d27ef221c4d69a10f910d5af67fc0f1fcf6107e283fe76  prototype/examples/method_definition.rs
43574bac2bf3206325aed700bc81e2abe41baea42ac87b5c25f077b33c58d72c  prototype/examples/method_revision.rs
26b6c469e509bb4e340f9c66bf96af233762d64b3cace73bd72d1288b8dd3ff1  results.txt
```

### 两份独立回执及处理

| 实际身份和 UTC 时间 | 归档及 SHA-256 |
| --- | --- |
| Codex agent A，`/root/m01_d1_ag03_i1_a`，2026-12-26 04:49:42–04:50:06 | agent-a.md，`442976610e08ca8268bf8ae6ea2367df4bfb8ef4316339123e9ba7063c31806d` |
| Codex agent B，`/root/m01_d1_ag03_i1_b`，2026-12-26 04:49:47–04:50:13 | agent-b.md，`d48fcad25ff0ef805834d6acd0f0de07d14f81fd392887c095d62f7eee1c7229` |

1. 采纳 A/B 的实施建议。用满规模稠密图核对成本，补 128 与 129 边界、冗余支持和未使用角色、Unicode 分隔符、多错及多种声明顺序。B 指出多门槛测试同时破坏两处支持却依赖首错顺序。保留原始套件在独立工程复跑，正式测试将失效条件限定到一处，保留定位断言。
2. 采纳 A 对门槛位置的建议，示例展示原声明 index 和 item。采纳 B 对 Revision 的建议，使用文档说明同 id 与严格增版两项条件。均不改变公开语义。
3. 采纳 A/B 的联调建议。逐项支持不证明实际可同时提供。产品核对组合、同版异文、角色主体及能力代次，B 分验旧版失败与新版通过，C 核对目标与来源版本。实际检查依赖上层，不在 M01 构造执行与授权替身冒充验收。

## M01-I1 · 正式实现待独立评审

[使用说明](../../design/method/README.md) · [内部设计](../../design/method/01-definition.md) · [公开入口](../../../src/method/mod.rs)

Rust `134aa6a80f6c8e8399c173ef05bf6ab4b661a43b`，上游沿用 D1 同一提交。主工程 Cargo.lock 未改，Cargo.toml 随并行模块有调整，本模块无新增依赖。主工程只新增 Method 专有文件和 src/lib.rs 一行导出。归档 `R2/M01-I1/`。request.txt 的完整 20 块材料和 files.sha256 在送审前逐块复验。验证结果脱敏后再求摘要。

2026-12-26 04:53 UTC，正式代码在独立工程先复跑 D1 原始 12 项契约测试和两个示例。继而隔离多门槛测试中的单个失效点，保留定位断言，示例按原声明下标展示门槛，差异见 comparison.txt。独立工程离线格式、全目标检查、严格 Clippy、测试、两例、严格文档构建全部通过。主工程按同版源码复验模块格式、库与相关目标检查、严格 Clippy、测试和两例，均实际结束并返回 0。未运行主工程全量回归。

两工程最终各通过 17 项公开测试与 1 项内部测试。内部检查 4096 种无自环四点图的次序、环与祖先集合。公开检查包含自环、128 与 129 项边界、未选角色和多余支持、分隔符、多错与同版异文。128 阶段稠密图含 8128 条前置边和 8192 个门槛，独立 release 测试进程一次耗时 0.07 秒、峰值 11760 KiB，包含准备数据、成功编译和移除一项门槛后再次拒绝，未设性能承诺。

2026-12-26 04:54 UTC，Codex（`/root/method_author`）五视角自评通过。角色各自匹配且不得拼接条件与证据，计划保留原定义，门槛覆盖限直接或间接前置。两个示例展示拒绝、补足支持和修改前后顺序。实际身份隔离、能力组合、来源、工作受理、履约证据与跨端恢复按 D1 登记继续联调。未调用外部模型，两名独立评审待完成，本轮尚未通过。

### 实现材料 SHA-256

```text
2cde5c3ec21e48a497203e8b44e5f3f4bb6b41c3d4bba5c0c676c1bc8d34a9ab  request.txt
a074408806308947639acd9e9decb784295c1bcf3098dab3be09c7979dca903a  files.sha256
8491cadfa96b2d12c5e44203d13c6564cdd562705c71e944aa6b13ccc77c6833  self.md
129ccc17398a042d8431034ea733b1be5665c78d46016adc0ec96b37514662b6  scope.txt
41a07efb6999f275faa75d96ea4ed532eefc3179296719cee842b0254b32c923  docs/baseline/method/definition.md
132ed70cdcc1d941f89ac8d16d93ab38e6f8bf508da4fe5096a19490ec530605  docs/proposals/method-definition.md
9fd473925ec367aef46063f225a36c3be72c28b02ff00d7bf8608aed2685c004  docs/design/method/README.md
67132df86ecbcce2d5ffe7a42ebf60c507200b81de45c78b2136ad108974ea15  docs/design/method/01-definition.md
329777c013a680825a7d83f0cfac3425bb9ab0d3a4164573207ea13a18b9e1c9  comparison.txt
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
0b5514b674cfc44a082c5407a13856e23f2ee8c507f285998cf29b2b7d6390ee  src/lib.rs
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  standalone/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  standalone/Cargo.lock
bc2aa572eaea4cc1c89bab5f955fcda6cb4958d07a282d19f900233f4d081e28  standalone/src/lib.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  src/method/graph.rs
a1a3a520cbde5270638cd18b70e61b88cd41ea953b26305b842b4d5427169002  tests/method_definition.rs
adb68b21977bb6ecbea80982dc11f253d159f68c941e67990904118a36998ce2  tests/method_limits.rs
0d2d0affdf040e8db20955419c50af93601f01ce21a0cd90e46f4b0c79f9f0d6  examples/method_definition.rs
43574bac2bf3206325aed700bc81e2abe41baea42ac87b5c25f077b33c58d72c  examples/method_revision.rs
83aced9a77ed597ad595d0049102b08339cf2864cd92712f8978727cc304d7ee  verify.py
eab50b1b6e6a2a40f9ce427d67a50082362dba586b33e34cd54c12e25e0c7671  results.txt
```

```text
身份 /root/mh_i_a，UTC 2026-12-26 04:55:12 至 2026-12-26 04:55:47。
评审人为 Codex 独立 agent `/root/mh_i_b`，开始于 2026-12-26 04:55:18 UTC。
评审结束于 2026-12-26 04:55:55 UTC。
2cde5c3ec21e48a497203e8b44e5f3f4bb6b41c3d4bba5c0c676c1bc8d34a9ab  request.txt
f649f41c803e1cc211d66968b6c3c10de80589ca3adb6999a3e19136c001c0a7  agent-a.md
b717558d50b85e839c95c2c64a0445bb7dbc4f9586a1cc87ba516259d47fee0b  agent-b.md
8491cadfa96b2d12c5e44203d13c6564cdd562705c71e944aa6b13ccc77c6833  self.md
ae07a4896d12a45cff7aa261d8797d59d175c9c925ff443d318d8b6f27e3cca2  integration-review.md
3c9a3e4822e6657e86d0b3da9a0191aaca03e2d878691967826993ce3eb5f93e  fixture.py
ca79e06730489a8d3e2449d6805ac5aa2dced0561673971d5d03143dc3db852f  more.rs
c99b1a325aa0ac2610c47c9f0b70f5b9ed9609d29647369139015fb7e366b568  extra-check.log
```

集成自评与两位独立评审均通过。A、B 逐项核验 20 块、逆用差异核对 D1 三项原件，通过五视角审查。A 指出临时复验工具对路径空格和可执行文件选择过于乐观，补用 Cargo 目标名、测试标志和参数列表单独运行 release 稠密图。B 建议分别验证能力、约束及产品对应两种列表越界。追加四种单一超限输入，均精确得到 Limit 与对应字段，另跑的两项测试通过。以上只增加归档证据，不改变送审版本。采纳真实交接建议，产品层复核实际检查主体、来源和修订，展示时按授权给出差异，不直接输出完整定义。M01-I1 通过。

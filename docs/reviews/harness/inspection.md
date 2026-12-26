# H01-R2a · 可信只读查看

[上游与目标](../../baseline/harness/inspection.md) · [黑盒契约](../../proposals/session-inspection.md)

## H01-R2-D1

基准 e66eb056b。Codex 自评通过。选用独立快照而非可写者，避免激活或新建历史。隔离工程只带会话组件。原型借用旧状态回放，未把旧写者能力作为新接口。按契约独立编写的五项测试均通过，保留 12 项旧测试和一个写入失败复验。示例从请求本身核对操作标识，再查新修订。原型仅用于可信夹具，磁盘异常与并发交给正式实现。真实文件读取须在检测日志不存在后再核对标记，已建标记可与首次提交交错，判损坏前须重查。格式、状态错误与权限单独测试。

评审由 Codex 先自评，另两名新 agent 独立核对同版原件。以下摘要均为 SHA-256，材料和日志随 R2 归档。

```text
- 评审人为 Codex 独立 agent `/root/h01_d_a`，无继承对话。开始时间 2026-12-26 04:57:03 UTC。
结束时间 2026-12-26 04:57:47 UTC。
评审人为 Codex 独立 agent `/root/h01_d_b`。开始于 2026-12-26 04:57:15 UTC，结束于 2026-12-26 04:57:57 UTC。首词 Water18，尾词 River81。Rust 送审基准 e66eb056b。实算 `request.txt` 共 73,578 字节，SHA-256 为 `0017066f59bd135b04e2241076b85223710855907af8d2dc3ea48e4f72a761c8`。
f067b52739f74a79a2dc7a1a3f8adee00e7b202c4bfa7c4dda818b6d059fc9a3  docs/baseline/harness/inspection.md
fe66b2bc85f062a692c110b07be164828b3d9f559aac6b2232855b3302e7a568  docs/proposals/session-inspection.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
0017066f59bd135b04e2241076b85223710855907af8d2dc3ea48e4f72a761c8  request.txt
af07ba59776894d6e8d18b856b79a88d0a411a6932bb61cb341393df27919460  agent-a.md
fab5e0783c949e5e4a84172989a154a5373013280249b761790545149557acc3  agent-b.md
2889921cba5b4b964747aeab88382d2205a8b89d0de0f0da239be8f3c549d099  results.txt
362d050d9304d66c0dd61d34fc78e603aabe576da56ce4e0443c4860ff8713e9  prototype.rs
d5cfaab6079441d0160ab63f7627833acf108eca0c8e0053f9a7d0609e1b6fc0  isolated.sha256
9dd378dfd3b74bd43709a137b87c9e069ce5b05140237a444b926122733897e1  isolated.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
e690b2736f147ddd6d67cab44c9297405562de617cb55c0bcfd878fd1ccc7e04  before.log
```

D1 未通过。A、B 均独立指出原型委托的旧 since 对窄指针平台使用截断转换，可能把越界查询解释为全量读取。自评原先只看 Linux x86_64 的结果。该平台是 V1 的承诺范围，但通用接口不应依赖截断。保留 2^32、最大游标及所有原断言，改用可失败转换。采纳两方对示例的建议，找不到操作时返回，避免示例继续中断写者。正式轮补首次创建交错、未知版本、摘要正确但重演失败和重复操作。

## H01-R2-D2

Codex 自评通过。基准 224662b23，会话代码与 e66eb056b 相同。检查共享切片入口的转换错误、越界分支和只在命中后继续的示例。独立工程原 18 项与示例复验通过。未在 32 位机器运行。

```text
Codex 新 agent `/root/h01_d2_a`，2026-12-26 04:58:30 UTC 至 2026-12-26 04:59:05 UTC。
Codex 独立 agent `/root/h01_d2_b`，Rust 基准 `224662b23`。开始于 2026-12-26 04:58:34 UTC。首词 Water18，尾词 River81。实算 request.txt 共 73074 字节，SHA-256 为 `0b7e8f4a148db23d0286ce2b60a9bd9617de860da140895423e8cd8ddf8dc63b`。
结束于 2026-12-26 04:59:09 UTC。
f067b52739f74a79a2dc7a1a3f8adee00e7b202c4bfa7c4dda818b6d059fc9a3  docs/baseline/harness/inspection.md
fe66b2bc85f062a692c110b07be164828b3d9f559aac6b2232855b3302e7a568  docs/proposals/session-inspection.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
0b7e8f4a148db23d0286ce2b60a9bd9617de860da140895423e8cd8ddf8dc63b  request.txt
ac8d46f6ede7ff7d17f0a0cd4771ee919635f9140857ca0ceab2a09e7635ac1b  agent-a.md
b6fc698583d727b6e0366294259db1bdd8fc99d42779e032dfdc8516ed5c928d  agent-b.md
494b360d71f01143bfb94790f91b4b8b23447d608e78fadb38b64ad1726abc75  results.txt
362d050d9304d66c0dd61d34fc78e603aabe576da56ce4e0443c4860ff8713e9  prototype.rs
faa6fc00aebcb05fa177b8c667d0b35b5a3d302f1b7f515848a2def65f3af46a  isolated.sha256
d2d39f933f1344369b3f643571909f2d3ee1fd1790bb4c1ef95b88f23792e3e2  isolated.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

D2 通过。A、B 各自完整复核 15 块正文与断言，确认两处修订。采纳确定性初建交错、无效状态且摘要有效、未知版本等正式验证建议。示例明确区分另一次写入和只读查询。

## H01-R2-I1

基准 224662b23，Codex 整合自评通过。正式查询不创建标记、不抢写锁和重启。与写者共享私有目录、声明限制、解码、摘要和状态重演。只移出记录、绑定、状态。首次未命中再看到标记必须复查，替换时旧 inode 无链接可重查。主工程 26 项（含 1 条旧 runtime 回归），独立 25 项，两个工程各运行一次公开示例，严格 Clippy 与格式通过。原型两组新测试和旧会话测试摘要均未变化。另用内部故障验证有效摘要但非法序号、状态、重复操作及未知版本。示例仅增加一句说明。

```text
Codex 独立 agent `/root/h12_a`。UTC 起于 2026-12-26 05:04:26。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `31cf8e21bc7e3bf01b557aaa8f2bc2779764089957645dc7480b264b25a08141`。分段读完 1–2526 行，91166 字节。按分隔符去掉各块末尾额外换行，清单、正文均 20 项，逐项实算 SHA-256 全部相符。覆盖现状、D2 契约、三份设计及索引材料、主工程会话模块、三组测试、示例、两套工程所列构建材料、独立导出、结果与示例差异。仅核阅卷内内容和运行记录，未实际运行工程或另查引用材料。
UTC 结束于 2026-12-26 05:05:03。
实际身份为 Codex 子代理 /root/pl_h_b。起始 UTC 2026-12-26 05:03:24。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `31cf8e21bc7e3bf01b557aaa8f2bc2779764089957645dc7480b264b25a08141`。分段读完 2,526 行，逐块去标题和一个分隔换行后重算，20/20 项与清单相符。
结束 UTC 2026-12-26 05:04:07。
f067b52739f74a79a2dc7a1a3f8adee00e7b202c4bfa7c4dda818b6d059fc9a3  docs/baseline/harness/inspection.md
fe66b2bc85f062a692c110b07be164828b3d9f559aac6b2232855b3302e7a568  docs/proposals/session-inspection.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
813ab992e79be547919a431046b3f01b95976d450540795abc846daa6e11fbdd  docs/design/harness/README.md
cefa6e61002e65713d996ebf3acb3a35bf43240eca77a0f4441a8a7ef2004879  docs/design/harness/03-inspection.md
f34ded6af0afe3852f5624360cec7e6cc7d470f79bc3d4e63b55d7c36f68587d  src/harness/mod.rs
4df1f63b744ed9c998a0403514139b7f3ee25ea28a3a8524cf958d76f7238232  src/harness/session.rs
fe4a45dd688c11643197bfa81383d2d995175909e3ac001e937b0ef652fd1efc  src/harness/storage.rs
a5b8b35e7881d32e6def3353e666ed7bd5fb4618a54255c4bef7879f3ddd924d  src/harness/inspection.rs
028038f924a101e373e76da22b6babf760a6906761237e1b44e42c6f520c4868  tests/inspection.rs
bd88cab524fceed9c36f64fadf8d136fa39a21e4be161daceda6e87afbc0376e  tests/inspection_disk.rs
58d3c686c0d32504b5a57b6a81130264f049dba1014fd2d4dd1fadb73d003597  tests/session.rs
07aaa95ba1665cdb44cd8e89084d6aad4acce5f1fc96a5c234945e8b42cc220f  examples/inspect_session.rs
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
31cf8e21bc7e3bf01b557aaa8f2bc2779764089957645dc7480b264b25a08141  request.txt
1ccff1666bdbdbff8169cccb776d5f872989b9759fab9b778303003f2f40c41e  agent-a.md
07de9d77a1f74d44349f4b50e5fa3feff30b680e8011d33ddad409a0a8182bf4  agent-b.md
e25ed65678839415838ddf8a2a5810aaa6695b87dd4b3a40d63851e77bac45a7  results.txt
48aef06005596ed2dcf1ed6e360494221595a2c1521c2a71d4eb16411203cd8a  patch.diff
ce0c965ef1c6b7cf9e7c797f8ef1901f60f1c16fe4971dcda735bc84a70919ae  isolated.sha256
44b0cba281c254d9175b0f6f46e84683eaacd7837c40fa66145f5a73c990f702  isolated.log
130d6b12a9b95c5619deeb6156d5cd195cb56c20c85fefb5c00d2ca30b9a0ea4  main.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

I1 未通过。A、B 各自复算 20 块，通过五视角检查后都指出目录链接、不准确的路径错误分类与依赖 procfs 时误报缺档的问题。原自评没有覆盖带末尾分隔符和缺少系统挂载的情况。补测 I1 的目录链接及无目录搜索权限，均出现预期失败。采用相对目录句柄与 openat2，拒绝目录路径所有链接。仅子项缺失视为未找到。补未知系统故障、权限、重复 ID 不同动作、公开入口和运维提示。修正开发时的 Errno::ACCESS 拼写后复验。

## H01-R2-I2

基准 224662b23。Codex 自评通过。Linux openat2 不跟随路径内任何链接。仅对固定目录下单名调用 statat/openat，不能把父级或挂载解析失败解释为不存在。系统资源错误和路径拒绝分别处理。主工程 29 项、独立 28 项，格式、定向严格 Clippy 与示例均通过。以普通权限做无搜索权目录反例。原沙箱禁止创建命名空间，经授权用独立 bubblewrap 只读挂载测试程序、系统库和一项合成会话，不挂载 procfs，读取修订号为 1。

```text
- 实际评审者为 Codex 独立 agent `/root/h01_i2_a`，无继承对话，未调用其他模型。
- 起始时间为 2026-12-26 05:08:11 UTC。首词 Water18，尾词 River81。
结束时间为 2026-12-26 05:08:55 UTC。
评审者为 Codex 新会话 agent `/root/h1_ag_b`，起始时间 2026-12-26 05:06:41 UTC。首词 Water18，尾词 River81。分段通读 request.txt 第 1–2714 行，实算 98,529 字节，SHA-256 为 `71e8008f5e674768eb3fdfe96115af083be266753236e4bef452409bf8f286b2`。按各块边界扣除分隔换行，顺序、路径及正文摘要 24/24 相符。覆盖五份现状、契约和正式文档，四份主源码、三组测试、示例、主 Cargo.toml、四份 SDK 专列材料及六份验证材料。只评本卷，未另读工程或自行重跑。SDK 重合部分按卷首说明共用。
结束时间 2026-12-26 05:07:15 UTC。
f067b52739f74a79a2dc7a1a3f8adee00e7b202c4bfa7c4dda818b6d059fc9a3  docs/baseline/harness/inspection.md
fe66b2bc85f062a692c110b07be164828b3d9f559aac6b2232855b3302e7a568  docs/proposals/session-inspection.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
813ab992e79be547919a431046b3f01b95976d450540795abc846daa6e11fbdd  docs/design/harness/README.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
f34ded6af0afe3852f5624360cec7e6cc7d470f79bc3d4e63b55d7c36f68587d  src/harness/mod.rs
4df1f63b744ed9c998a0403514139b7f3ee25ea28a3a8524cf958d76f7238232  src/harness/session.rs
fa9f21814378f09185f8b962c18a9aa0b9df5f7b4b70e1b95e5d694cad5cbe6c  src/harness/storage.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
028038f924a101e373e76da22b6babf760a6906761237e1b44e42c6f520c4868  tests/inspection.rs
37d161a651661bc49625350932981ea8dafd4ef655c6e8948eac3be769ca0148  tests/inspection_disk.rs
58d3c686c0d32504b5a57b6a81130264f049dba1014fd2d4dd1fadb73d003597  tests/session.rs
07aaa95ba1665cdb44cd8e89084d6aad4acce5f1fc96a5c234945e8b42cc220f  examples/inspect_session.rs
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
71e8008f5e674768eb3fdfe96115af083be266753236e4bef452409bf8f286b2  request.txt
f51d83962575df46a3591cf5fc7a088a6968e1c492359487936b5f270204e569  agent-a.md
1498c78c7b5699711e8fca3fe8105b7292a349f310a0cd8ee72ac19e13bf9d6f  agent-b.md
a9042be3081d7548fff452205a3ef98e2a1f4a17a94fbaa376623a5478df5781  results.txt
2ad807cec12feb5f71e3424338bc6a3769d65b7fc10295aaeb35080c87035d3a  red.log
4ff4c8dfeeeca6cd67056640336d123ec3d2badf7618f051a8ccb4c0740c0aaa  more.rs
b2bb08ab0611048de493baedc156bc000bf7d9756e5708ff91518517f681a07e  verify.sh
65e181a935be01f9e6d01ae668f846223fb59a6b2a312a03486aecf87b8303e9  probe.log
48aef06005596ed2dcf1ed6e360494221595a2c1521c2a71d4eb16411203cd8a  patch.diff
ce0c965ef1c6b7cf9e7c797f8ef1901f60f1c16fe4971dcda735bc84a70919ae  isolated.sha256
3fd7195c0eb3a61b08e4363334a1035b07e0178be22920593f08b0873319b2d8  isolated.log
be1db5c377de8f3967ee86918c9321cb4939fb39eb8202e5088bad2b6c9b8d93  main.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

I2 两轮闭合。两位新评审各自逐块核对 24 项，均明确通过。A 建议验证完全相同的操作连序号也重复，附加独立测试生成有效摘要后确实返回 Corrupt 且文件不变。两方提出的长历史问题在该附加测试中量测。release 构建、8192 项 256 字节共前缀操作 ID、2550886 字节文件，读取一次耗时 1.154 秒，测试进程峰值 12008 KiB。线性查重逐项重演引入二次开销，写者节点补索引后按相同夹具复测。B 提议保留无 procfs 探针，已归档，环境具备命名空间权限时可复跑。权限拒绝实测为普通用户，root 会跳过缺搜索权限断言。有界重查和故障提示在后续宿主接入时再验。

```text
1322964e94e22ceb9a8d2a6a76815562d9ce30e31579a43f63bb8a47021a16fd  scale.rs
134b4b58fa0957bd7c8381d9c566e80605e87c1697af1991bda87e057e075898  scale.log
```

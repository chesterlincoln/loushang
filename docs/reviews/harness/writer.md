# H02-R2 · 有效写者与提交回执

[来源](../../baseline/harness/writer.md) · [外部设计](../../proposals/session-writer.md)

## H02-R2-D1

基准 224662b23。隔离的原写者三个反例全部失败。原型以 H01-R2-I1 为输入，查看仍委托原实现。Codex 自评通过。锁、目录、日志任一被替换都须冻结，原地等长改写与检查标记也要拒绝，同根独立会话可以正常操作。七项通过，示例以归档目录重查证明未误发回执。原型只验证相邻调用之间已经完成的变动，正式实现应由存储自己负责身份核对，持有路径和文件凭据、控制有界读取、在提交前后验证、故障后阻断后续写入。未解决同用户恶意并发或应用层授权。

```text
Codex 独立 agent `/root/h12_a`。UTC 起于 2026-12-26 05:05:10。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `bbee93f236394c39f026977d3920585cdd8ea305b69134c0850e9112cdc9cc47`。分段通读 1–1801 行，67873 字节。清单与正文各 17 项，逐块去掉分隔用的额外换行后实算 SHA-256 全部匹配。覆盖现状、提案、两份相关设计、独立工程清单与锁文件、导出、会话与存储内核、只读入口、委托原型、七例、示例、运行结果、原始三例及失败日志。仅按卷内静态材料和记录评审，未自行运行工程。
UTC 结束于 2026-12-26 05:05:38。
Codex 新 agent `/root/guard_work_b`，起始 2026-12-26 05:04:58 UTC。校验词 Water18 / River81。实算 request.txt SHA-256 为 `bbee93f236394c39f026977d3920585cdd8ea305b69134c0850e9112cdc9cc47`，67873 字节。逐段通读 1–1801 行，按分块去掉各一条附加换行后，17/17 个正文 SHA-256 均与卷首清单相符。覆盖基线、提案、两份正式设计、隔离 SDK 的清单和锁文件、全部会话源码及原型、测试、示例、验证记录、旧用例和红例日志。仅按卷内证据静态评审，未另跑 Cargo。
结束 2026-12-26 05:05:26 UTC。
b03106e2b32dbefb910a495d7dd37b22d0942a1a06aa24b8def21b06e2128a1b  docs/baseline/harness/writer.md
06255692b220a1ff1d0f1ab5bd4011f4409c0c3034536d63b1ad8ae164d77396  docs/proposals/session-writer.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
cefa6e61002e65713d996ebf3acb3a35bf43240eca77a0f4441a8a7ef2004879  docs/design/harness/03-inspection.md
bbee93f236394c39f026977d3920585cdd8ea305b69134c0850e9112cdc9cc47  request.txt
e9f10dded691f86954bcc3c6e763abcced0bcc77266d895e42cc8c3346261fbb  agent-a.md
ad7df3473b661afc84b859eb117a913896bf69bacf79b47e1de630ce236cf549  agent-b.md
db30cd6401b29fe3b4ffe4974e0abae7b0e2138e4c4ee44ec5d6550774c45d08  results.txt
d3eddd16835c5f3307bd4981cf9af8b2f23b2d2d19b74875b9ea3c4a7dd4c3bd  prototype.rs
1cf155462d46c7489a90254a5eeb77aca500910ff389e8e0b1410f85d59574c9  isolated.sha256
6215cd4d27d54e4e75e8baa5b809dc8c03fddb0d508d1e1fd1126770dc115309  isolated.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
5cb1db4b46040fd9f0d40969a2ef789ae514e9b13c7159d9085b7471d3abb6bc  before.rs
5b0826aa3b260d43876389770cba32af312bd5553e22057530c5693fa58d0424  red.log
```

D1 通过。A、B 各自核验 17 块原件，无阻断。后续采用原路径复核、固定文件句柄与实际候选字节验证，补覆盖替换和发布后的异常。原件中 03-inspection.md 为 H01-R2-I1 版，已从 request.txt 解出逐项复算。H01-R2-I2 改为目录描述符相对读取并补路径错误分类，未变更本节点公开写入契约。正式轮使用新版本重验两路与交互。

## H02-R2-I1

基准 de137be00。Codex 自评通过。采用发布前后核验、描述符和候选摘要，内存成功前不发回执或更新新操作下标。补验自动恢复前非法非空标记、同字节替换、迁移两个原文件至新目录、权限和硬链接变化、发布后替换。独立 40 项、主仓 44 项（含不属于本次节点的 runtime 和插件 4 项），各跑两个示例与严格检查。原有 7 项全部保留。查重改用每会话私有索引，同一份 8192 项、长公共前缀记录读取单次从 1.154 秒降至 49.27 毫秒，测试进程峰值由 12008 增至 12988 KiB。两次单机实测不作为性能保证。

```text
评审者为 Codex 独立 agent `/root/guard_hw_i_a`。UTC 开始于 2026-12-26 05:13:49。首尾词 Water18、River81。实算 request.txt SHA-256 为 `0b02c2b4d79e239e0fe3c9a2f9d69293babfa7493e4e2ebd9f3e08fef52fe2f4`。分段读完 3322 行、123067 字节。按分隔符切出正文并去除额外换行，哈希匹配 26/26，清单无剩余。范围包括全部基线、契约与设计、会话模块及 identity、四套集成测试、两示例、主工程清单、独立工程清单锁文件与导出、结果、差异及规模实验。仅据卷内代码和运行记录判断，未独立执行 Cargo。
评审结束于 2026-12-26 05:14:18 UTC。
评审者 Codex 独立 agent `/root/pl_guard_i_b`。开始 2026-12-26 05:12:39 UTC。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `0b02c2b4d79e239e0fe3c9a2f9d69293babfa7493e4e2ebd9f3e08fef52fe2f4`，123067 字节，3322 行。已分段通读，26/26 块逐件实算摘要与清单相符，卷内无遗漏或中断。仅核阅本卷附载的结果，未另行执行工程。
结束 2026-12-26 05:13:26 UTC。
b03106e2b32dbefb910a495d7dd37b22d0942a1a06aa24b8def21b06e2128a1b  docs/baseline/harness/writer.md
06255692b220a1ff1d0f1ab5bd4011f4409c0c3034536d63b1ad8ae164d77396  docs/proposals/session-writer.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
5da3e10c0b40a79ef9b809cfa71db361f5af6854ec17a254dbb5fbe0727e0701  docs/design/harness/README.md
f34ded6af0afe3852f5624360cec7e6cc7d470f79bc3d4e63b55d7c36f68587d  src/harness/mod.rs
11fa87752d06adb9d74ca18d2f36475c0cc12df18a84042e7d6480256fe1f04e  src/harness/session.rs
382f5ec19aebaf44c43ded31e5483f371cb8a612263a84a8e16447a27126fdcc  src/harness/storage.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
028038f924a101e373e76da22b6babf760a6906761237e1b44e42c6f520c4868  tests/inspection.rs
37d161a651661bc49625350932981ea8dafd4ef655c6e8948eac3be769ca0148  tests/inspection_disk.rs
58d3c686c0d32504b5a57b6a81130264f049dba1014fd2d4dd1fadb73d003597  tests/session.rs
07aaa95ba1665cdb44cd8e89084d6aad4acce5f1fc96a5c234945e8b42cc220f  examples/inspect_session.rs
adbfeb534678a86526551d37714dfaf1a96d7170b8e140e780ca088eb3975171  src/harness/storage/identity.rs
9dc8a5cece2b258606cdf1c52f5acebc6df7bd5d692ba8cdabbfbec67187db35  tests/writer_identity.rs
61ac254c8120c42b16007f31f430a3abb052c3b84710e3346148339829d275f6  examples/writer_identity.rs
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
0b02c2b4d79e239e0fe3c9a2f9d69293babfa7493e4e2ebd9f3e08fef52fe2f4  request.txt
afabc318dadf6f7dd68c53894eb9408a1380bb66d068038a03e01c50f75d2b83  agent-a.md
c05addf34a99b277602ee21f949761fe7610fc70a0cfcbea9483c5ed101336c3  agent-b.md
c4c4a19852609ecddb6f113ebf592e903c8235e1647226a0adc2761757576cb2  results.txt
84e3841e6e34928405ca66000b9342c0a34b0f3cffdf7952eee651dbee1e811e  patch.diff
ce0c965ef1c6b7cf9e7c797f8ef1901f60f1c16fe4971dcda735bc84a70919ae  isolated.sha256
38b7f7872ce91e5efe3ca132017622332a7fe48f0e2616a8d0fb76d54506c528  isolated.log
36f8c5cccc4a5707f455ba121df338ee7a1b91af142be523440ff824b2cd8bcd  main.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
1322964e94e22ceb9a8d2a6a76815562d9ce30e31579a43f63bb8a47021a16fd  scale.rs
50fe2564833fa139f528eed08e76f89f6ae7aee29d583d0b8072b89fb1243f7b  scale.log
37889cb1959d5e7b1de1cca5207a468479690940136880838067eeb9b4f58031  intermediate.diff
469a8904265f22bd5266752f6c093407d68857b904236119b83aee2ad1c75813  extra-check.log
```

A、B 分别核实全部 26 项，五视角均明确通过。A 建议将完全相同操作、序号和动作重复加入常规套件，当前通过附加 scale.rs 复验，在下次更新重演套件时纳入。示例最终查询的是操作号，原件已注明完整动作另须核对，展示时按操作号解释。采纳 B 在同步临时文件后、实际发布前的确定性验证建议。在隔离副本应用 intermediate.diff，仅在测试配置注入外部变动。Error::Io、内存 Idle、日志内存空、后续恢复冻结、外部内容不覆盖、目录没有遗留临时文件全部通过。失效后 state、since 只能读最后确认版，行为已见正式设计。原 inode 字节被改后原样恢复且核实时已一致的过程不能发现。后续限制单次编码峰值，在上层按会话预算约束输入。H02-R2-I1 通过。

# H04 原生会话发现与预览

[依据](../../baseline/harness/discovery.md) · [提案](../../proposals/session-discovery.md)

## D1

Codex 自评设计通过。候选排序不读正文，选取前后分别重放，范围为整个来源已授权的受信宿主。跨目录和同修订变更不能复用选取，旧人工结案保持只读。7 项独立测试和示例实际通过。Fake 仅用于合成、协作、无并发的临时目录，重复读文件和路径检查不能用于不可信输入。白盒需复验固定目录和相对无链接访问、非普通文件、原子替换、错误与容量、两种格式和上层集成。不能宣称多来源去重或可恢复。

```text
Codex 新 agent `/root/discovery_a`，开始 2026-12-26 05:40:12 UTC。首词 Water18，尾词 River81。实算 request.txt SHA-256 `56efb0b284c1b8adb06bbb2b072ca76b5e81a536ebbfc43643509656184342d5`，70381 字节。按 1–40、41–570、571–1190、1191–1855 行全读。按路径顺序逐块扣除额外换行后，16/16 个 SHA-256 与清单一致。覆盖现状、提案、检查和结案设计、Cargo、库入口、harness 及 discovery、inspection、session、settlement、storage、identity、契约测试、示例和运行结果。仅审卷内材料，运行结果取自卷内记录，未自行运行。
结束 2026-12-26 05:40:41 UTC。
/root/discovery_b · Codex 独立 agent。UTC 2026-12-26 05:40:51 起。
UTC 2026-12-26 05:41:36 完成。
07a06a85720de6e2a5b6524e6e03c1b25f9ce57aabc492342d396b87ae6a3f48  docs/baseline/harness/discovery.md
eddaa2abd660d5bfe9a0be23ab45d018180635bfa5fe6c49cf0f8c8685dceb15  docs/proposals/session-discovery.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
56efb0b284c1b8adb06bbb2b072ca76b5e81a536ebbfc43643509656184342d5  request.txt
ab495f6196f9774ebb8636713d623e87c30ffcf05d65a9d718918cbbe5556322  agent-a.md
76251aa1080ff7afe4a3a48cda074a64c46d8c172013c606392a98257d1c19ed  agent-b.md
bfdfb1cadbbb6badca892c57b93b1f2069b99cb284b0faa4a30bcf307e254ba9  results.txt
c4b1322053b93068f23915335122498edcd33e23a0c1b1a2cc03b059d4b58ea7  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

两位均确认 D1 通过。采用固定目录实体、同一受限输入、复查格式和旧状态、失效展示与翻页建议。

## I1

Codex 自评通过。正式版固定目录，摘要和预览不混用输入，错误隔离到候选。与已知绑定查看复用解码、回放和日志缺失二次查询。11 项发现测试包括活跃写者、格式 1 旧结案、目录替换、同字节和空白变化、异绑定、异常条目和容量。主仓定向 58 项与示例，独立 61 项和四个示例通过。首次独立补验的临时 socket 路径超过系统限额，改用短目录别名创建并保留断言，追加 FIFO 测试。首轮联合命令中途退出，主仓与独立工程均重新执行。无 procfs 探针初次误将 String 作为 Path，修正类型后无 procfs 只读目录能发现、预览和核对原操作。所有权、删除与客户端准入尚待上层验收。

```text
实际身份为 Codex 独立 agent `/root/h04_impl_a`，未继承对话，未调用外部模型。开始于 2026-12-26 05:44:58 UTC。首词 Water18，尾词 River81。实算 `request.txt` SHA-256 为 `2621c846a348d91740d9cf8f13dcb4a406e16838ba965f2b7da07f5f4fe77fd8`，共 113619 字节。
结束于 2026-12-26 05:45:43 UTC。
评审身份为 Codex 独立 agent `/root/h04_impl_b`。UTC 开始时间 2026-12-26 05:46:33，结束时间 2026-12-26 05:47:24。卷首词 `Water18`，卷尾词 `River81`。
07a06a85720de6e2a5b6524e6e03c1b25f9ce57aabc492342d396b87ae6a3f48  docs/baseline/harness/discovery.md
eddaa2abd660d5bfe9a0be23ab45d018180635bfa5fe6c49cf0f8c8685dceb15  docs/proposals/session-discovery.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
1add95ef1877b4982027ac7390e5651791970e8293a6c5acb8b7e1f919000ca6  src/harness/mod.rs
fc1961db7cdcc303e3ba21ae8881c32513c04da70dffb13616bec0e333aa9494  src/harness/storage.rs
15899458e60f2839129b97857b9be60e1838f8b7d7c900ab66db13200663a597  src/harness/storage/discovery.rs
395e436da5d0f9f28dc6d4c92d3c83da766767062f97f8289d0ab73a581e38c0  src/harness/storage/identity.rs
c5811e819a74bc9b434500b3d0364beddbba88806838f08863c5a1d0ab6fc3a0  src/harness/session.rs
0012877251418ea84dffaf9f4a598c86aed71ef60395bcc10c90a8da2fabd1da  src/harness/session/settlement.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
45996fa7aca9c5190f0498b468512c048af25e2bde78008cab2a5d5e80b316b7  examples/session_picker.rs
499efc870d00547ccf2a523a15f9bc35d6f979439d6906d5efb80cdc839c2e71  tests/discovery.rs
2621c846a348d91740d9cf8f13dcb4a406e16838ba965f2b7da07f5f4fe77fd8  request.txt
5ca721e7d12e83613a3df47bc08562158247d477c83c4674a6ec30933367bd1d  agent-a.md
a7b986b34d573f9b77e2dd292f977d42aa17d8dbaa5eaad29f1b6dbc18956424  agent-b.md
7e7f91fd4408b074001bf47dfcc98906f1dfd6371697194ada82f1b7c8e650ed  results.txt
71828a01b928863d9b9b847776ccf91e172f992d34051d8f8489ae9285268778  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
04fae56fe825bd83fd5ddaf48fe99a9ccbca30d0f842ff7acb7e80f0372787e2  first.rs
13f42541829f751c11a253c845b8de3c7146ffe03796a00dc4ddbbdafd603d63  first.log
861bea6f6bc6c6afd6b9f1505090b0f3a6648b51ea2e6ebea9c97877e002fe79  more.rs
b2bb08ab0611048de493baedc156bc000bf7d9756e5708ff91518517f681a07e  verify.sh
f33b7df222b9afd936846a5af817d1a16a64c347dccad91e61cad1d8bec9c307  probe.log
```

两位独立评审均阻断，采纳。目录可读但不能搜索时，枚举器再次打开目录可能被拒绝。I1 误报 Io。以非特权用户和权限 0400 实测，新增用例在旧代码实际返回 Io。另采纳不在筛选前打印候选标识的建议。并发测试只证明观察到的版本完整，未强制造出所有交错。

## I2

Codex 自评通过。打开枚举器和迭代两处均复用 read_error，权限不足与系统错误分别按 Denied、Io 处理。主仓 59 项、隔离 62 项通过，原失败用例在两处均通过。独立探针首次漏建测试目录返回 Denied，补建私有目录后重新验证无 procfs 的只读发现。示例对未核实内容仅显示错误分类，已在两处复跑。

```text
Codex 新 agent /root/batch_a，开始 UTC 2026-12-26 05:49:40。校验词 Water18 / River81。实算 request.txt SHA-256 为 `a25ce683d093aff03d2625953d48071efa337ab3bf0d4cc31f972eb304013ece`。按块去掉额外换行后逐一核对顺序、路径和 SHA-256，23/23 相符。逐段通读第 1–2534 行，含现状、提案、三份设计、八份核心源码、示例和契约测试、隔离 SDK 三项及全部六项验证材料。只依据本卷，验证结果取自随卷日志，未独立运行。
评审结束 UTC 2026-12-26 05:50:05
Codex 新建独立 agent /root/batch_b，未继承对话。
UTC 2026-12-26T05:49:45Z 至 2026-12-26T05:50:11Z。
07a06a85720de6e2a5b6524e6e03c1b25f9ce57aabc492342d396b87ae6a3f48  docs/baseline/harness/discovery.md
eddaa2abd660d5bfe9a0be23ab45d018180635bfa5fe6c49cf0f8c8685dceb15  docs/proposals/session-discovery.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
57964b2bd6cd93e9baed3243eb57733d4438ea1e298008addde4c38c06a88a8d  docs/design/harness/03-inspection.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
1add95ef1877b4982027ac7390e5651791970e8293a6c5acb8b7e1f919000ca6  src/harness/mod.rs
fc1961db7cdcc303e3ba21ae8881c32513c04da70dffb13616bec0e333aa9494  src/harness/storage.rs
bd78c4efc0b5d4d3f33ad5e4c92d4bc37dcb27cd42245e99ecc70f484183d885  src/harness/storage/discovery.rs
395e436da5d0f9f28dc6d4c92d3c83da766767062f97f8289d0ab73a581e38c0  src/harness/storage/identity.rs
c5811e819a74bc9b434500b3d0364beddbba88806838f08863c5a1d0ab6fc3a0  src/harness/session.rs
0012877251418ea84dffaf9f4a598c86aed71ef60395bcc10c90a8da2fabd1da  src/harness/session/settlement.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
55effd40eb773424925760458e9b657542fea8f1b184c031a070932a3023baaa  examples/session_picker.rs
80ced8065d72606a4b1c9504dd75472b443bff35629bf1bdfc07ee3fa3c79c93  tests/discovery.rs
a25ce683d093aff03d2625953d48071efa337ab3bf0d4cc31f972eb304013ece  request.txt
cffcf218c1c04e8c3b17fb69d3077423057222440942d0825f2e9eb1909f4eb7  agent-a.md
090ef2f12ef0c5be6ca1ca2a61a6f194ba4ddee3c306bb53246862f4f05aca22  agent-b.md
5c20c6205385211134e148555913efe148f4a21f952ceaf51901811375ae5a61  results.txt
71828a01b928863d9b9b847776ccf91e172f992d34051d8f8489ae9285268778  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
cfa82ecedf7995bfe8ee6323c14821215af978889a5998cd1b6fae19ff412ecf  no_search.rs
ef8cd563265372bdb839c242879aae71b483ff0a10a5951212957d2b5386deb9  red.log
861bea6f6bc6c6afd6b9f1505090b0f3a6648b51ea2e6ebea9c97877e002fe79  more.rs
b2bb08ab0611048de493baedc156bc000bf7d9756e5708ff91518517f681a07e  verify.sh
f33b7df222b9afd936846a5af817d1a16a64c347dccad91e61cad1d8bec9c307  probe.log
10948f04110cccdf9827cbd6b5f39aa4cd1421a4944a8a1395d98e8681901793  uid.log
```

I2 两名独评均通过。按建议另以 UID 1000 明确禁止 root 跳过并复跑权限反例，uid.log 为评审后附证。过滤后空页不代表结束，设计已说明迭代规则，端侧完整翻页在 P07–08 验证。未承诺未经筛选直接展示或恢复。

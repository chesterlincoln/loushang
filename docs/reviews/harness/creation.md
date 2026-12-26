# H08 · 只新建空会话

[依据](../../baseline/harness/creation.md) · [公开操作](../../proposals/session-creation.md)

## D1

Codex 设计自评通过。分离创建和接管，重交回执丢失的请求不会导致别人正在进行的工作中断。复用绑定和已核实的来源，调用者持久保管请求依据。检查旧写者、旧扫描、遗留的链接或文件、冲突、目录临界和并发争用。独立 SDK 格式、检查、严格 Clippy、8 项内部及 6 项契约测试和公开示例通过。示例用两个同名项目、不同 ID 演练丢回执后的核实，保留最终人工确认。进程互斥和原有 open 仅用于原型，正式版本需要原子占位、防覆盖发布、同步故障和多进程证据。尚未验证上层请求和首发。

```text
Codex 独立 agent /root/workspace_queue_a，未继承对话。UTC 2026-12-26 09:03:01 至 2026-12-26 09:03:35
身份为 Codex 独立新 agent `/root/workspace_queue_b`，未继承会话。校验词 Water18、River81。实测 request.txt 共 37140 字节，SHA-256 `ca9b86ac821f6bd6ad5dc6c237f6a04116bacf6a360fc8a512eac8679b9e8706`。分段通读 1–45、46–450、451–734，按路径及原字节核对 14/14 块均与清单一致，包括基线、提案、三份依赖契约、SDK 清单、入口及类型、发现与新建、全部公开测试、示例、结果和基础清单。按卷首以 097d757ee 既有依赖为可信边界，未查卷外文件、未重算基础清单中未附的八份文件、未重跑 Cargo。无评审中断或漏读。
评审 UTC 时间为 2026-12-26T09:02:44Z 至 2026-12-26T09:03:14Z
7b1be94a03b37e67f0469198dbaa36bc32bd51ff3e26c2675e83e19106443f5d  docs/baseline/harness/creation.md
7b83e47c197a8fdf251180f093a7c86c1946de099e2e3ce2b4785e2d10bad55e  docs/proposals/session-creation.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
ca9b86ac821f6bd6ad5dc6c237f6a04116bacf6a360fc8a512eac8679b9e8706  request.txt
1f41af177b71147533fbcab1e2a420c65bf727fe80ac136b186ffbc1dd90d142  agent-a.md
1cc7dfe3c5e3fab263a953920089a940b540e6db9b51ccea27e28467719d3911  agent-b.md
3b4c6b1dea029f14693dddeca0b79ad2296c40a73d84d08da7c68ca2f54e2381  results.txt
3f4eda0f58a974a950584159e3302e883d93daa42dec79fbc5adaadad135b7ae  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
4279d2aaf62dce296556bad1096cab5cdf0bb51aacfbd5a30d1c06dfc2d397cd  base.sha256
84d262482dd3c43b19e49c9351fbc9bbae3d31febcb21752f3960380eee459ee  interleave.diff
6d44108fb7fd58939a74a82b3acf2b6ff411bb041100ef2960f460f52101a80c  probe.log
5ae074845b50ee65e9700f2071759700d04f9276068d34d93e649425b3d848db  probe.rs
c754576b0b142975300d74f43938f52e6da9d7afd21d7c2f48539a150dde987b  pressure.rs
822a533bae63e00520802205033b7187a907a0d006426f1aa817d40f2b19108c  trials.log
```

D1 两位独立评审均通过。采纳按来源跨进程串行、排他占位、原子防覆盖、剩余两项竞争、发布故障和示例说明建议。送审后补验同一原型，8 个独立进程竞争重复 45 轮未暴露问题。随后另复制原型，以 interleave.diff 在查完名字、调用 open 之前注入一次完整的旧版外部创建和 Begin。probe.rs 应见 Running，实际为 Idle。未将原型互斥用作正式并发保障。正式版须对同一时序保护原有内容，不能复用旧 open。

## I1

Codex 实现自评通过。新建使用独立目录锁，在持锁的私有标记和日志上分别防覆盖，先同步目录再完成标记。核实同名和不同名的剩余容量竞争、孤立队列、占位后中断、外部日志抢先抵达与同步失败。复用设计原六项测试不改断言，示例明确丢确认应只读核实。主仓严格 Clippy 及 92 项定向测试、独立工程格式、检查、严格 Clippy 及 89 项测试通过，示例两端各运行一次。

第一版把多进程竞争与立即接管放在同一测试程序。观察到一次释放后立即接管返回 Busy。另做 Linux 锁继承实验，子进程在 exec 前可暂时延长其他线程已关闭的锁寿命。证据不足以认定当次唯一原因。分离派生进程测试，保留原始断言，独立工程 20 轮每轮七项全过。早期脚本在失败后仍执行示例，已改为遇错退出并单独核对测试结果。应用端仍须正确处理 Busy、保留原请求和不确定的发布结果。

```text
Codex 新独立 agent A（/root/create_lifecycle_a），UTC 2026-12-26 09:10:50 至 2026-12-26 09:11:28。首词 Water18，尾词 River81。实测 request.txt 为 114218 字节，SHA-256 为 a9a3bbcdadb46b6d6e0a635bda713dc91a32aacddeae92a029e267932ecf6e65。清单按顺序核实文件名与正文原始字节，27/27 摘要一致。
Codex 独立 agent /root/create_lifecycle_b，开始于 2026-12-26 09:12:51 UTC。实算 request.txt SHA-256 为 a9a3bbcdadb46b6d6e0a635bda713dc91a32aacddeae92a029e267932ecf6e65。首尾词 Water18 / River81。通读第 1–2677 行，按字节剥离分隔换行，逐块核对路径、顺序及 SHA-256，27/27 一致。覆盖现状、提案、H02/H04/H06/H08 设计、发现与创建、存储与身份校验、两套集成测试、示例、SDK 清单与接口，以及 review 下 11 份清单、日志、旧版和实验材料。只核验卷内证据，未复跑工程或另审依赖。
结束时间 2026-12-26 09:13:23 UTC
7b1be94a03b37e67f0469198dbaa36bc32bd51ff3e26c2675e83e19106443f5d  docs/baseline/harness/creation.md
7b83e47c197a8fdf251180f093a7c86c1946de099e2e3ce2b4785e2d10bad55e  docs/proposals/session-creation.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
ac28f18eafea12b323c07a6906517ea291f98353a20c23317eb29291b779577a  src/harness/storage/discovery.rs
217f2b596c70c20ead6c79eeb95b50bfb57420da8d00110cbe1fdd4c542aa93c  src/harness/storage/discovery/create.rs
63e90847954374cec60b6574834796a7a2989061617154c9dc025a3c86926045  tests/session_creation.rs
9652bccd2efebb852492210edf76fd9b5faad3fd2849b1de6a3d9c96c85e556d  examples/session_creation.rs
e98cdf2e59969a6d2e66e1a7284724cf98dffc1e9c0f1c532abd38f8def93b3e  tests/session_creation_process.rs
77f3c5432f4f3593e65408e97546ef94656db4d7ba57db7ecd1bc5099d62c6a6  src/harness/storage.rs
b50f768168f8278580f1a6cd28bf299460a085518300a673f981fc0db488a282  src/harness/storage/identity.rs
a9a3bbcdadb46b6d6e0a635bda713dc91a32aacddeae92a029e267932ecf6e65  request.txt
bb0e61c25ca1d2a2932555b3b7b8bbbd194086a7d36890fdfee40e2b1b46a54c  agent-a.md
2d7000926e7d771b8239100981297060c530a98ba6c0d1cdc6fe5e1f406b056a  agent-b.md
3372793cb88cd48748106951250ab2c157d7c78682469b7a57b62b24a261c137  results.txt
2a657bbccd1020f5acb50d22322baf4572bb87f67ed92ce73dc9df2332492f53  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
c4e38a6455dbae4aa2d8c2b2bc45216f6df88734e0b6a6d85241eaa9fa894d31  base.sha256
0fd54c484255679c13891452e700f436f3663d456c8dc229b104a09ff8bfd675  main.log
00f17f7467b74d171949234896f8ec601c0f355024b7e46f990078111ed8bef1  repeat.log
84d262482dd3c43b19e49c9351fbc9bbae3d31febcb21752f3960380eee459ee  interleave.diff
5ae074845b50ee65e9700f2071759700d04f9276068d34d93e649425b3d848db  probe.rs
6d44108fb7fd58939a74a82b3acf2b6ff411bb041100ef2960f460f52101a80c  probe.log
52fc0c1f30a2ced7eeaf20acb22a2ff0d73b782fbe0a227ba5b3066ad17f5312  before.rs
9f40c493b6a667cb1e2d17a9e0d018388c0c0efbe24850afdadf93127042bbdf  before.log
573cdda2c0b336a3da78294047b0c14980e89bfa63d36b441e2f8626e82f624e  inherit.py
949960b47865aaf4d51992331b15792a05fe442b5205f5073d9cb76b8b425e98  inherit.log
```

两位独立评审实现通过。按 097d757ee 核实原存储依赖，后续 HIN01 在 storage.rs 仅加入 inputs 模块声明。采纳写入前须先占位、不能自动换号、明确冲突残件的建议。与 HIN01 补验见 BATCH-H08-HIN01。目录只剩队列时拒绝创建，已确认的请求接管后隔离。程序内独立子进程测试仍由外部运行器限制总时长，额外 20 轮每轮设 20 秒超时。没有将握手本身改为超时协议。审批、应用端持久请求及分支仍须另验。

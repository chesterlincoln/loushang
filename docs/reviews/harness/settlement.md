# H03-R2 原执行方确认中断结果

[来源](../../baseline/harness/settlement.md) · [提案](../../proposals/session-settlement.md)

## D1

Codex 自评设计通过。按原授权时点交付单次报告责任。原 H01 仅凭文字放行的失败用例见 before.rs 和 red.log。独立 SDK 原型沿用旧存储，暂用路径与克隆前缀模拟身份，新的动作仍留在临时格式。15 项契约测试与示例实际运行，验证四种终态、跨目录同名、拒绝伪造和丢回执。示例让用户看到即使文件存在，原执行方仍可确认未启动。生产须补实体身份、格式版本、错误与预留、实际 AppHost 和客户端语义，不能在启动时接管遗失凭据。

```text
Codex 独立 agent `/root/settlement_assembly_a`。开始于 2026-12-26 05:20:55 UTC。卷首 Water18，卷尾 River81。实算 request.txt 为 110014 字节，SHA-256 `0afcaeee0b3f6656e27fd625b388b8b3bcaf5f43f8721b631a42f16427829f1b`。
结束于 2026-12-26 05:21:34 UTC。
评审者为 Codex 新 agent `/root/settlement_assembly_b`。UTC 开始时间为 2026-12-26 05:21:59。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `0afcaeee0b3f6656e27fd625b388b8b3bcaf5f43f8721b631a42f16427829f1b`。分段通读 1–3117 行共 110014 字节。按卷内次序逐块核对名称及正文原始字节 SHA-256，18/18 相符。覆盖现状、提案、两份设计、旧 AppHost 服务与测试、SDK 清单及全部模块、测试、示例、执行结果、旧断言和失败记录。只用本卷，无额外运行或外部模型。
UTC 结束时间为 2026-12-26 05:22:31。
b5fa58ccb4270a598c5bdb845d99e69896eeca60dcee0ba819b5a798e5f21427  docs/baseline/harness/settlement.md
67ee70661578b8a5de6a52834df81c0f01c4632ba7b5f3933bf88c22b15c32a3  docs/proposals/session-settlement.md
69f3d95d895b62f5f7f20cda04b02c0c20d0ad9d762a01091b4bdb4df44cafd0  docs/design/03-continuation.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
c250b588116035a212bbe46c98be71a0b1b4f7f3850b220056255769fc64d1e0  src/apphost/service.rs
e6b5f4cb6923315870cecd53a3fe9916d784124a06746e994017dc65a55b06d3  tests/apphost.rs
0afcaeee0b3f6656e27fd625b388b8b3bcaf5f43f8721b631a42f16427829f1b  request.txt
2874b99696d973d10dbaa5a54db6288b7ce3c4ebe463e3af95e2e4d29cd72b0d  agent-a.md
a1cfb48e7187944d60a90af1e1bf2d55adf38183303cc3d8145f02f6c31d4530  agent-b.md
336982a763254c69b08d843381d7303e454841938d49721af8d7a4628b4ce3c4  results.txt
dd2c2aa4407b80ad7d4a5a6b9e20b66e6f2097409fe23409286a437127039202  isolated.sha256
c0e0549af88dc21dfbb2da0f0033e0b21bff616ed360bb4b3bfa08165fa2e9d2  before.rs
2a3c242f66efcec1dced1538f4c43a0daf03991632725940f7fb8c074b0b5882  red.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

A 阻断，B 通过，本版不通过。接受 A 指出的同目录异会话反例。D1 模拟器只比较路径和事件，D2 追加反例实测错收并提交第 6 条，随后补齐 Binding。双方均提示应用层、续接与存储验证边界，采纳。

## D2

Codex 复审通过。原型独立运行 17 项和同一示例。检查异会话确认在提交前和查询原回执前均拒绝、同一会话两批次交错、未调度尾项不会因结案复活。示例加入同操作重交。补明备注只能写一次和服务生命周期限制。

```text
- 评审人 Codex 独立 agent `/root/session_revision_a`，未调用其他模型。开始于 2026-12-26 05:23:31 UTC。
结束于 2026-12-26 05:24:10 UTC。
身份为 Codex 新 agent `/root/session_revision_b`，未继承对话，未调用外部模型。始于 2026-12-26 05:23:44 UTC。首词 Water18，尾词 River81。实算 request.txt SHA-256 为 `e25c4f5935f815137eb14d38e688db3fe83912246234636e67c76ac63ca0e8d9`。分段完整阅读 1–3241 行共 115396 字节，按块头及正文后追加的换行拆出原字节，清单 19/19 个 SHA-256 全部匹配。覆盖现状、提案、两份历史与共同设计、原 AppHost 服务与测试、SDK 清单、库入口、所有会话及存储模块、测试、示例、本版结果及两次反例材料。仅审本卷，未独立执行工程。
结束时间为 2026-12-26 05:24:16 UTC。
b5fa58ccb4270a598c5bdb845d99e69896eeca60dcee0ba819b5a798e5f21427  docs/baseline/harness/settlement.md
be2c56752e5a4b3435eb8ebabc193d2252d9539db438e155f5a63ab048195b2f  docs/proposals/session-settlement.md
69f3d95d895b62f5f7f20cda04b02c0c20d0ad9d762a01091b4bdb4df44cafd0  docs/design/03-continuation.md
e50e688c76d28fdab89621f574215283cef029ea167b8ee98bbe3e866a1d02f5  docs/design/harness/01-session.md
c250b588116035a212bbe46c98be71a0b1b4f7f3850b220056255769fc64d1e0  src/apphost/service.rs
e6b5f4cb6923315870cecd53a3fe9916d784124a06746e994017dc65a55b06d3  tests/apphost.rs
e25c4f5935f815137eb14d38e688db3fe83912246234636e67c76ac63ca0e8d9  request.txt
b5ce03c7a5c7cb5d7de6e7045a986ef6329f219e28ff1decd7bf0a328f46d515  agent-a.md
b7813244c314c5eb9593dee81c170638c0e1a1db400e650d4bf647005731d56f  agent-b.md
1910aafb50a5742a5a20126760ce59c8c77c81304ca2aeab5dd1936c18b5162b  results.txt
7094b330e6100070b0db7866285ce958abfaa86fcfddf1ca277ecbd502757172  isolated.sha256
c0e0549af88dc21dfbb2da0f0033e0b21bff616ed360bb4b3bfa08165fa2e9d2  before.rs
2a3c242f66efcec1dced1538f4c43a0daf03991632725940f7fb8c074b0b5882  before.log
233fd885d22428dfc7446e0b172e6093eb265122229fc23b28429c7e53fdd3c6  red.log
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

A 与 B 均通过 D2。正式版采纳实体身份、决定关联、最大转义、发布失败、旧版只读和应用增量投影验证建议。未验证进程死亡后的持久执行者。

## I1

Codex 自评通过。关闭旧版文字放行，按首次批准、原执行方、确定终态和清理的约束核对。凭据在写者关闭后不占锁，持有两个描述符，绑定此前缀和实体。独立测试替换标志、历史及失效写者。测试注入替换前 I/O 错误和替换后同步未确认，核对重开见到的不同历史，重试只落一条。格式 1 含旧 Resolve 时只读。未知版本测试改用 3，仍拒绝把格式 1 普通记录错标为 2。服务验证换控制者、拒绝观察者、增量字段、重开与实际 NotStarted 投影。SDK 与端侧示例用公开接口说明为什么有文件不代表已执行。

主仓定向严格 Clippy、66 项及 4 示例、Web 脚本语法与交互原型和示例通过。独立 SDK 格式、严格 Clippy、51 项和 3 示例通过，含容量补验。真实客户程序 UI 和执行器持久核实仍须另验。首次 release 容量试验在临时目录配额耗尽时失败，指定独立临时目录后同一测试通过，debug 也通过。本轮仅检查本节点与直接受影响的服务和客户端路径，未替代整包和实际用户验收。

```text
**通过。** 仅裁决本轮 P03.1c 原执行者仍存活时的确认协议，未发现该范围内的阻断问题。实际身份为 Codex 独立 agent `/root/sdk_impl_a`，未继承主对话。本 agent 在此前另审了 AG04，未收到任何 H03 其他评审意见，本节点只使用本卷。
UTC 起止为 2026-12-26 05:29:18 至 2026-12-26 05:30:19。
评审者为 Codex 独立 agent `/root/sdk_impl_b`。首词 `Water18`，尾词 `River81`。按分段完整读取 request.txt 第 1–5622 行，实算 SHA-256 为 `5141b5a02b3ed650a1fcd156c732c5137a81df976c5596ae28ea0ebcd4bcb931`。按卷首规则逐块剔除额外换行，37 块路径集合与清单完全一致，37 个字节摘要均相符。另核实 SDK harness/mod.rs 与主模块去掉上层声明后的字节一致。只阅读本卷，未执行 Cargo、Node 或外部模型。下述实测结果来自卷内日志。
评审时间 UTC 2026-12-26 05:31:03 至 2026-12-26 05:32:10。
8dd76460b75be42fcf983f8a11b7d15afe80a02afafe38ac2704e091b02c82d8  README.md
b5fa58ccb4270a598c5bdb845d99e69896eeca60dcee0ba819b5a798e5f21427  docs/baseline/harness/settlement.md
be2c56752e5a4b3435eb8ebabc193d2252d9539db438e155f5a63ab048195b2f  docs/proposals/session-settlement.md
4021f3b6f0b39b2bb69b6a931804b8db4d26bcdbf101f4d65bfe1eb0f579118a  docs/design/harness/01-session.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
d981f874555a97c13724b83042bbc2da1d1103727ad4e8814c7a409785bb83e5  docs/design/apphost/01-service.md
5a0dfd66f8222bee1eb4db52a6a8f27cd9902aa1adcc1ccf550501df2d7d4742  docs/design/apphost/02-clients.md
d0c2803e3814b16b846d8644a26875f0058944a35cc64332f7f9d6e9241ee163  docs/design/apphost/03-web.md
5246aa7e1fd646322f53fc5f2c25f2cb6332d52f32a9b9c80b6da9b793c944be  src/harness/mod.rs
c5811e819a74bc9b434500b3d0364beddbba88806838f08863c5a1d0ab6fc3a0  src/harness/session.rs
0012877251418ea84dffaf9f4a598c86aed71ef60395bcc10c90a8da2fabd1da  src/harness/session/settlement.rs
dc8f854ddf1e346814a0175f5193285afc2dc45fea2a0c259a21e484fffc689e  src/harness/storage.rs
395e436da5d0f9f28dc6d4c92d3c83da766767062f97f8289d0ab73a581e38c0  src/harness/storage/identity.rs
ba41259f4e0f2c9ef37ec17003162aa9e9b0836c51ee237194c94fed51a0c1c7  src/apphost/mod.rs
9bee3ad3df359f9afe03a51a02f57ed54c8f67422a1005a8c876d8f28ec9acee  src/apphost/service.rs
90a4d362b92b52ebc9d4e21c11a15db44781518548c3b63ebcfaf0b9fe0e2225  src/surface.rs
82a01c10fe5ea3abbd5da7bb7a82af2211fdbaeef9442281bb05d3cabdb222be  src/terminal.rs
0f9046a05a85be678bf0c9deeccaa003056be5aca0c412c86ebe6abd5546b601  src/clients/mod.rs
19c4341a5bfd0f87ae033f21b6d0bc9563f0b27190f5a7dc89255891307efc29  web/actions.mjs
f3375b67b3ee61a72faf74c95b319da823da29dc6e18361084538724f233897f  web/index.html
9260f349dcff5c2dd933816ae5ca2dfa95440f116bba1e1ad1900f00bc4d3385  web/app.mjs
a072f7e50238f41faeab772e9e7966cd27214340dc883cd3a03e4a1727d9969f  tests/apphost.rs
7a6e475eb35fee8be363b7ca77fe63e6b684a2f0748f44c393e4c8d6d9487b11  tests/session.rs
cdb0019a77cad6534e857f30ad1435e785646b4dada79bb5c437f3bc657b8ee3  examples/session.rs
b9a8b835a3443c3bcde931e7ca90b4c2f1424f6bf1b91c97c3bd1618a347c1c4  examples/client.rs
43b6395765755e0aef68d0e9d5cdc6650d3c482e5cd7507ea0ac8f3efa8c4df5  prototypes/surface/fake.mjs
df2351f2d7c5eea2d658adf7768fd9c6151fc0cf71a2bf2167b985b34890020a  prototypes/surface/test.mjs
69f3d95d895b62f5f7f20cda04b02c0c20d0ad9d762a01091b4bdb4df44cafd0  docs/design/03-continuation.md
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
324723b48d7cba3645127f9404a3d021e8162994327cf1fa87cea391688cc1bd  src/harness/runtime.rs
16b84109758e5b2369022653c38b9ec2a3e30a604ef369f293c63836c5577d68  src/harness/governance.rs
5141b5a02b3ed650a1fcd156c732c5137a81df976c5596ae28ea0ebcd4bcb931  request.txt
e6c844a43e7f07ba9d89a5ff9e003eff2cf05ebc1b1fe63f8c67552acb0de4f3  agent-a.md
0dc9b0aa9416763c148999776b2d86da04e2a3c40c6a385d32d0b76ba8d2683f  agent-b.md
80fa478c602f997ac2ac9509db971d28ff1bae8756f5b008c628bdf8bd91fb30  results.txt
96d3fb254897385896e7d75c551e4735f68211c2b2cb3d0a5e1f75caaea3cc11  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
9b7c9d246f94160594ce6c28e8fbc665fe90f070c094a00e2ceca06f0e097526  quota.log
d4dbaa634536be499da73e2ade2e6b9b939c6f0fa8b5a2d5e67945884087b5bb  more.rs
1e74fadf4f555145d503b1efaf798572fcb8a56ae50018f05f4c19581d63daf5  extra-check.log
```

两名未参与本节点开发的新评审者均通过，分别核对 37 项内容和执行日志。二人也在同一批次独立评审了 AG04，未互看结论。按建议在同版独立 SDK 补验两条磁盘反例，固定同一标志和事件仅换工作区绑定时，原凭据返回 Stale。有效摘要混用旧 Resolve 和新 Note 在两个格式下均被拒绝。两项均通过，见 more.rs 与 extra-check.log。此处仅关闭原执行方仍存活的 P03.1c。

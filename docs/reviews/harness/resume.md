# H06 · 从已核实的本机历史接管写者

[依据](../../baseline/harness/resume.md) · [提案](../../proposals/session-resume.md)

## D1

Codex 自评通过黑盒。准备期间只固定只读对象，展示绑定与原始状态。取消时不干扰活跃写者。旧准备不能自动切换到同名新文件。六项测试及示例通过。确认没有审批复活、失联结果仍由原执行者确认，删除记录不会被串行原型重建。序列替身不支持并发，在取得锁前检查后又调用 open，仅能验证调用方式和无竞争用例，不能用于正式恢复。实现必须原地获取已有锁，不能再经过创建路径，并应把确认新鲜度的最后检查放在锁内。

```text
Codex 新独立 agent /root/restore_host_a，UTC 2026-12-26 05:54:18 至 06:09:02（读取和核验）。只读本卷，首词 Water18，尾词 River81。实算 request.txt SHA-256 为 286711d8d91e1a760d4b770bb08ee98aa135af5c23bd6f6178cc652736537907。77,345 字节，第 1–1986 行分段通读，按分隔符扣除额外换行，清单 18/18 路径、顺序及正文 SHA-256 均匹配。覆盖现状、提案、H02/H03/H04、SDK 清单和入口、会话与命名、核实与结案、存储与发现及身份、测试、示例和验证输出。未另跑工程命令。
Codex 新独立 agent /root/restore_host_b。UTC 2026-12-26 08:37:46 开始。首尾 Water18 / River81。实算 request.txt SHA-256 为 286711d8d91e1a760d4b770bb08ee98aa135af5c23bd6f6178cc652736537907。分段读完全卷 1–1986 行，77345 字节。按分隔符去掉正文外的换行，逐项比对顺序、路径和字节 SHA-256，18/18 相符。覆盖现状、提案、H02/H03/H04、清单中 SDK 全部清单文件与模块、测试、示例及运行结果。仅审卷内材料，未另行执行。
UTC 2026-12-26 08:38:26 结束。
82d52dfa4823390b90ca7c09b15905cea0c275e5ee78231382ffca38e708f471  docs/baseline/harness/resume.md
4dc5eff7f3fd0707c2dc6294a1f9d31addd9cde0c10a9638297780ee43cf2f58  docs/proposals/session-resume.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
286711d8d91e1a760d4b770bb08ee98aa135af5c23bd6f6178cc652736537907  request.txt
b0d2428869be3f2bd80451c463e5f6142d608150eb85a3a1d5725e511227e77f  agent-a.md
2377ed1d32877aa0c5bb6b32031afcfd25d13cafbd16e9da90ebbeb496ed4f39  agent-b.md
8698425c3d09ec578ba311c2756a98b3129f7d33037b50fdb7306a39169fb8ea  results.txt
1b55425a8743727cf566bc7cce12ab3a9241c51d7f9582a021ed1dc8c26fef3d  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

两份设计回执完整，均通过。A 在中断前已完整交卷，B 在恢复后独立完成。采纳锁内复核、状态错误优先级、目录权限、旧历史和中断丢回执建议。新增交错与权限断言在串行替身实测失败，仍有活跃写者时替身提前判断 Stale，目录只读时替身延迟返回 Io，正式版应分别为 Busy 和 Denied。根目录无法打开沿用 H04 的 Denied，已选文件消失为 Stale。

## I1

Codex 自评通过。锁定选择持有的标记后重新检查目录、标记、日志身份、写权限和字节。没有初始化、创建或按路径 open 的后备动作。验证原写者仍持锁优先 Busy，失去目录写权限报 Denied，主仓与独立工程均以 UID 1000 执行。重试仅在已核实的版本上继续，补验未决状态再接管不重复中断，确认丢失后通过新选择找回原中断。示例核对完整动作并说明错误处理。主仓 101 项、隔离 78 项和六个示例入口通过，双选择竞争另重复 15 次。未覆盖非合作写者、远端控制者与真实任务接管。

```text
身份为新会话 Codex agent `/root/takeover_a`。开始时间为 2026-12-26 08:42:02 UTC。仅审指定 `request.txt`，未调用外部模型、未再委派、未查看其他文件。
结束时间为 2026-12-26 08:43:06 UTC。
Codex 新独立 agent /root/integrate_b，开始于 2026-12-26 08:43:09 UTC。实测 request.txt 共 138477 字节，SHA-256 为 67849b57fa167320a93fdd93f300baa69e058feed83a483126df1e5b17124280，首词 Water18，尾词 River81。分段通读 1–3510 行，按正文原始字节逐块复算，清单 24/24 一致。覆盖基线、提案、四份设计、主仓及隔离 SDK 入口、会话与存储全套卷内源码、两套正式测试、示例、替身对照和两份日志。仅核验卷内证据，未重跑 Cargo，未调用外部模型。
评审结束于 2026-12-26 08:43:47 UTC。
82d52dfa4823390b90ca7c09b15905cea0c275e5ee78231382ffca38e708f471  docs/baseline/harness/resume.md
4dc5eff7f3fd0707c2dc6294a1f9d31addd9cde0c10a9638297780ee43cf2f58  docs/proposals/session-resume.md
db395747c87b2bf1c6bc77f71e1078e761131ad166805a8af2dd614e16670fea  docs/design/harness/09-resume.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
f1f8143c0ce5ded4926c503918a71367391cc82486800edc90df4b38a3cb9cca  src/harness/mod.rs
24d95d303cd609f358af2535c56efd492acc7a69391ac3fd5f322c61e34c9c1b  src/harness/session.rs
77f3c5432f4f3593e65408e97546ef94656db4d7ba57db7ecd1bc5099d62c6a6  src/harness/storage.rs
2d3a94c49168a57c60c39ede35a18a017e7827295fa05304b6ed8ce124045f6c  src/harness/storage/discovery.rs
4223c459dc954fd734e7f6cc5cce8f4f4130fc808c9f6826a057f94a1dee2d17  src/harness/storage/discovery/resume.rs
b50f768168f8278580f1a6cd28bf299460a085518300a673f981fc0db488a282  src/harness/storage/identity.rs
331e43a050d95028e3bd89a7688ef2a7bf151c815f11c21deb0d33016f5b82c8  tests/session_resume.rs
f040ffdfee82956a966b26c0daf22e2a26d3deb3947d1a65971c97d4e4f7d13f  tests/discovery.rs
b67311ab65a08f102e4aadc2d894c564cf5a4e6b335d30804f73a6e0e7214f04  examples/session_resume.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
d5bd2262cd0c59d45c6426c5157f15c5386c725b51d8828c27c8e5f6f1ba0695  src/harness/session/naming.rs
0012877251418ea84dffaf9f4a598c86aed71ef60395bcc10c90a8da2fabd1da  src/harness/session/settlement.rs
67849b57fa167320a93fdd93f300baa69e058feed83a483126df1e5b17124280  request.txt
895c248e44f4c6c6c6b78c81b7d6858b9c28072adb9288b625069d7168a55ce2  agent-a.md
086d4e0373593e017201c9c14bc8f26aabb98d72d4bda97dc7bc8ebaade3dbfc  agent-b.md
d0f4d25cd30d3ba71672b06655001a76776d55a5ffeba2d444cf5ee59c7a251e  results.txt
2a657bbccd1020f5acb50d22322baf4572bb87f67ed92ce73dc9df2332492f53  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
669d2d07e9de772c01e0ef0ce3add34b7e86ff5cb358440c3a5c4b55b003b292  against_fake.rs
fd54d588000b2d2ba7d4225b0d6989fa0a5735a801c27f37a031293b699259c2  fake.log
65d3287f684eda5695f53ef090eea6d55fc4a830ad2d1a83a02341844a087878  resume_edges.rs
93ff4f5d963986559f1018f6e03fe2629cdc2da40b94323763670454cf76d084  duplicate.log
c0612b9e7f5d0bc45e3a60285ad5e5fc924b0e63b2ec16e5a78533edeacd7591  edges.log
```

A、B 分别逐块核对 24 份材料，均通过。补明准备前日志缺失但标记已完成的 Corrupt 与准备后的 Stale 差异。隔离 SDK 追加空闲态失去写权限、准备后标记被截空、准备前仅缺日志三例，全部通过。首跑有一项测试重复标注，已去重，单列重复日志，最终只计三例。持有期间失效按 Io 冻结，选择时身份变化可刷新，两种错误保持分开。产品接入时还应演示 Io 后按原操作核实，不能仅凭文件存在重试。

# H02b · 写者和目录占用释放

[设计依据](../../baseline/harness/release.md) · [契约](../../proposals/session-release.md)

## D1

Codex 设计自评通过。真实位置和当前授权仍需核实，持锁时独立尝试失败不能解锁。HIN01-I2 的并行测试出现两处非预期 Busy。另用 Linux fork 和 try_clone 两种方式构造被动持有的副本，后者在原写者释放后触发同一错误。最初测试直接访问私有字段编译失败，在独立原型放宽至父模块以构造夹具，正式实现仍应私有。原型在 Storage 析构时显式解锁。独立工程 40 项、格式、检查、严格 Clippy 和使用者交接示例通过。不能在 fork 的子进程运行复制的写者。原型未覆盖加锁中途失败和目录锁，正式版还须纳入 HIN01 共同申请与 H09 失败路径。

```text
Codex 新独立 agent A（/root/inputs_release_a），UTC 开始于 2026-12-26 09:35:28。结论为**黑盒设计通过，允许正式实现**。五视角均通过，无阻断项。原型仅证明已构造 Storage 的正常交还。以下正式阶段建议均需在实现评审中核实。
2026-12-26 09:35:59 UTC 结束。
Codex 新独立 agent B，/root/inputs_release_b，开始 UTC 2026-12-26T09:35:48Z。首词 Water18，尾词 River81。本卷第 1–15、16–510、511–1305、1306–1988 行分段通读，无遗漏、无中断。仅依据本卷，未另调评审。实算 78395 字节，request.txt SHA-256 4cb8406bf3bcba6a59dcf91fc56dc50c4343eb58446a9a7e40708a972c9fd2f4。20 块按清单逐块核验全部一致。另实算 red.rs 与 SDK session.rs 末尾逐字节一致，502 行确为释放原写者后接管的 unwrap。Cargo、fork 及反例运行结果来自卷内日志，未在本次评审另跑。
评审结束 UTC 2026-12-26T09:36:19Z
645378d86d818ff746a943c195c53a84d6e6f4e2e11f4c6a67eb770d5eb18d16  docs/baseline/harness/release.md
a6258285b50b8f282ddd52fa93fff5b126d45c0bc25ba49dc7bfebb5b561027b  docs/proposals/session-release.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
4cb8406bf3bcba6a59dcf91fc56dc50c4343eb58446a9a7e40708a972c9fd2f4  request.txt
7b399eeeed498cc0ae856e3f45acc7a0c8f37ad7f1e686c37eec14f107195143  agent-a.md
33483bb97e7f41c24180bff1d299c6cf7139f63810a200b860a6a59f5e8f1181  agent-b.md
00a0bb74eee29dcc625e37067ec2f4c1c221fc622ae2f0b6909e8027cf35cb30  results.txt
df0669df9d7088c2aa2ada2ca6ababdd8f2b7746c09059a6b440c263ff7122f7  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
69b91e2b8421f41e639615f63304ea733772948c78f718c3aad45025f367bf9f  initial.log
bb1492515c7e4d9d2d24a0f153512fc3a1dfafadef113e66ed45fe5076c7e7c7  red.rs
3fcf6b24cd6d48ee5a4e415736040683aa545eedf3e588117ef287d6c55a77f5  red.log
02c2697fe9607bdef19ffc111f6d59e7e685204d10a574115299a8dff17c27e0  storage.diff
573cdda2c0b336a3da78294047b0c14980e89bfa63d36b441e2f8626e82f624e  inherit.py
949960b47865aaf4d51992331b15792a05fe442b5205f5073d9cb76b8b425e98  inherit.log
```

两位均通过本轮。采纳 A 的构造前收尾和失败竞争者核对、B 的父子与目录交错及失败占用要求。示例增加绑定比较并将 Busy 提示限定为占用。保留初次并行失效的其他可能原因。

## I1

Codex 实现自评通过，基于 4e3d4785c。交还后允许下一位独立竞争，失联写者仍独占到放弃。所有申请入口使用相同的 HeldLock，依靠临时文件与路径分离使安装不必先解锁。仅测试在成功申请后保留副本。第一次精简 SDK 误含上层模块，第二次漏带 InputKind。修正工程入口并取原类型后 84 项、示例、格式、检查和严格 Clippy 通过，27 项库测试按 16 线程另跑十次。主仓定向 32 项及示例通过。仅移除 unlock 时四项新增回归全失败。原两项失效保留原断言。示例真实检查绑定，仅演练受信来源，不能替代宿主授权。没有验证崩溃时的主动释放保证。

```text
Codex 独立评审 agent A（`/root/release_a`），无对话继承。只读送审卷，未调用外部模型。UTC 开始于 2026-12-26 09:44:14。底座 `4e3d4785c`。首词 Water18，尾词 River81。实算 `request.txt` 共 175822 字节，SHA-256 为 `df90a2863288d7eb23b266f9d05dee4677bcceace579413493464b5c58ddfd9f`。
UTC 结束于 2026-12-26 09:44:59。
身份为 Codex 独立新 agent `/root/release_goal_b`。UTC 开始于 2026-12-26 09:45:43。实算 request.txt SHA-256 为 `df90a2863288d7eb23b266f9d05dee4677bcceace579413493464b5c58ddfd9f`。首词 Water18，尾词 River81。分段读完 175822 字节、4376 行，逐块重算 33/33 符合卷首清单。核对了基线、提案、四份设计、完整补丁、所附源码、示例、测试、SDK 装配、失败尝试、反例、变异及验证记录。独立工程清单 40 项中卷内有正文的 20 项摘要均吻合，其余仅据清单识别。仅审卷内材料，未重跑工程。
评审结束于 2026-12-26 09:46:19 UTC
645378d86d818ff746a943c195c53a84d6e6f4e2e11f4c6a67eb770d5eb18d16  docs/baseline/harness/release.md
a6258285b50b8f282ddd52fa93fff5b126d45c0bc25ba49dc7bfebb5b561027b  docs/proposals/session-release.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
18dc2ce5b63b2e1dcab332ab963bc09a65af8bd2d926bcd67a0cc47719aaa2ee  docs/design/harness/13-release.md
54a76927266239e0b715b963d638e9f899b1fc7a4cd2f530b750491d8c53b2b4  src/harness/storage.rs
ec5892338f96ff1ab108947b7adaa56ae8396a6b33d8c852059007a154173c4d  src/harness/storage/identity.rs
21253877c77e8359319c669ca7f3740a302198fd3560995822195e946e1a533e  src/harness/storage/admission.rs
9a4d8553be1488d5cabc9e003610a1533e9ff5018142f42cfc6227a52e3d1d86  src/harness/storage/inputs.rs
b71c1ff0b57e95fde2f10c41d5d76519f3776c5891fdbcc6f0cf55c2241ce201  src/harness/storage/release.rs
b1f78ffde7ee21d88f3051ae07120920850a86fe9a8cd1e17ba2db601f3b8279  src/harness/storage/discovery/create.rs
24f40d4e54e30a60969e3950bf8bc897a2cbd1bce23fc6e29589cbc5e86fbf26  src/harness/storage/discovery/resume.rs
4e4f588466eebefb88f654d5711d8ef24b2e92debcae8c35acfc45fd0eed62f5  examples/transfer.rs
2987869a584e883ea70184389a0f8d0037a17eab8f72f234dde62933251fe014  src/harness/storage/admission/tests.rs
b69d253242b0c260a92f935eff5209d1372e483f88b21d6fc16d5a5ae8ae980a  src/harness/storage/discovery.rs
70f53f90647096db3dd57824f4cf8169d72f6242abb39a1865cb9f702a202a55  src/harness/session.rs
38148017b93f95c185ceef3af650d20f56c91ac1cdecd85c5866fe154e3ca366  src/harness/session/inputs.rs
6b4bd8e917002e0c1824f8033dba384976351401cdc1bcf5418c3066ad9a228a  src/harness/session/inputs/tests.rs
e98cdf2e59969a6d2e66e1a7284724cf98dffc1e9c0f1c532abd38f8def93b3e  tests/session_creation_process.rs
331e43a050d95028e3bd89a7688ef2a7bf151c815f11c21deb0d33016f5b82c8  tests/session_resume.rs
9dc8a5cece2b258606cdf1c52f5acebc6df7bd5d692ba8cdabbfbec67187db35  tests/writer_identity.rs
df90a2863288d7eb23b266f9d05dee4677bcceace579413493464b5c58ddfd9f  request.txt
2f4fc5566fe0d472f301ba7f72b20ac7b91497a49b91118364ad30098c75c1b9  agent-a.md
a755dafca7c1a3c8a0d557e04a4043c772cba5a6b7ddd719a4898fc8f9e4f218  agent-b.md
c3a0ee9b32e3899eced8a749c10fdc0c0b787e51db894d922aa9f7d682971f3a  results.txt
e3ce396ddcd03a70b3f1f736ad651e38c5b4c0b7fd3cc22bc8e81c5f5da9b336  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
6c3f098c0f99d4645c5cf0965b875528b290d96477d9bd9de395b967eb79abd9  patch.diff
867df75400b61c84356538534f77017e83a164f306a269a610cc9adf0fe5c5a9  negative.diff
69070031b3e355cc36296cee3ced755821dcd4c328eb3e85ef83e546c3738379  attempts.log
bb1492515c7e4d9d2d24a0f153512fc3a1dfafadef113e66ed45fe5076c7e7c7  red.rs
3fcf6b24cd6d48ee5a4e415736040683aa545eedf3e588117ef287d6c55a77f5  red.log
2eab0d030325909fc2e1e865a24ff8d745df3a09ed3095b9b70951f83ab26898  verify.sha256
```

A、B 五视角通过。采纳两位关于 H08 文字同步和子安装期间父锁的建议。独立 SDK 另加 fork.rs，在发布前和最终核验后均暂停真实子安装。父写者两次均 Busy，返回后父可接管而子仍独占。保留原始 SDK 与独立补验的区别。

```text
c04ee4481173bd255b2526005bef6dcabbfed1ea29c6802bd6486ace14d48687  fork.rs
a9ef4b928fafc13551bf361c2faf8320dbd674b1db07b18a08dd39423940fdb9  supplement.log
```

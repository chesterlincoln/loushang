# H10 · 会话清理

[现状](../../baseline/harness/retirement.md) · [契约](../../proposals/session-retirement.md)

## D1

Codex 设计自评通过，仅限已授权的本机来源。清理绑定原版本、操作身份及整个队列检查点。保留同名占用、失联后只读回查与收尾。测试验证原写者、过期、活动中、部分结果、保留草稿、更换队列后禁止清除和独立分支原件。示例说明审批前提与丢确认后如何核对。独立工程格式、严格 Clippy、41 项定向测试及示例通过。原型在 H09 与 HIN01-D2 组合副本的可信临时目录直接模拟状态，未实现真实同步、文件身份保护、崩溃恢复和并发提交。正式实现以前述分支与队列契约稳定为前提，不能沿用模拟写法。工作引用、发布后保留策略及真实客户端仍需联调。

```text
Codex 独立 agent /root/retire_git_a，未继承上文。UTC 开始 2026-12-26 09:39:21。首词 Water18，尾词 River81。request.txt 实算 SHA-256 为 ebf2c50b4a1a4625ffa3fe5293cb2b58a28112e3cc5921740f5cb77d609460f5。
UTC 结束 2026-12-26 09:39:58。
Codex 新独立 agent /root/retire_git_b，未继承对话。UTC 2026-12-26 09:39:24 至 2026-12-26 09:40:03。首词 Water18，尾词 River81。
e09858eac1ff30566f57d83df42ce88be36a5d9a76d3274c717ddae7f795aefb  docs/baseline/harness/retirement.md
f2a3e766072675fb888286d4783944f93274d8972031e568819f2a2698123d78  docs/proposals/session-retirement.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
1ca709ca20721d68fba58e26742a5d57836779f97eb05c503818e5c746a9a108  docs/design/harness/11-queue.md
d04edfd0196b53a2294bf6e5281663e34743b7451a5e44596c944737ab3b0eaf  docs/design/harness/12-branches.md
ebf2c50b4a1a4625ffa3fe5293cb2b58a28112e3cc5921740f5cb77d609460f5  request.txt
9093343e9248e0adeafd94e557d59135753bfbf704a220c37ef2dc8602691fe2  agent-a.md
8e06fe1bfca036375faac75fee740de04eca92a5b4b3a0d0b180b3be76c0500f  agent-b.md
df7c2bab5239b58c0ec3b14f49997407ad332b07dc01dfe0b99de7fee78e3802  results.txt
b40c018bb7acc44a237e584656fa0e8e5276460350c8e2a6b4db0093fc02c961  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
af19b40546ffdf366d7e648e795e6a3ad994e782057dfc3e176bfa1f4956e219  baseline.sha256
bf2c5e02bf3eb70d7dd06f95385a5a63ab7521bb810c0dd7c2ee5aae3eea70f3  exports.diff
```

两位均明确通过黑盒设计。采纳 A 的持锁收尾、故障恢复、旧选择与 B 的来源独立核实、内部格式隔离和临时文件风险建议。原型 7 项底座重合，尚无共同准入。改在含 HIN01 的底座验证，清理不依赖可用新名额。按队列状态、落盘先后和身份冲突逐项复验。示例补充用户确认前的只读检查和丢确认后处理。

## I1

Codex 对 fdaa72ced97d0d4340e219b521546766c10ceba46f7066f7334de0d4ebf3fa2c 自评通过。产品保留分支和外部复制，工作引用及授权留在真实宿主。H06 获取不触发中断，HIN01 按原完整日志核对，H02b 持标记锁至两次发布各自完成。收尾先同步再移除并复核，私有记录和外部观察分离，完整摘要不提供认证。首次追加并发测试因局部闭包借用未编过，移交捕获后严格检查及 80 项主仓定向、94 项独立测试和两边示例通过，满额并发重跑 12 次。前 181 行测试与原型字节相同。使用者示例显式核实绑定、标题和原回执，用户准入在产品层另验。故障点为返回错误，不代替物理断电验证。

```text
评审者为 Codex 新独立 agent A `/root/retire_impl_a`，未继承先前对话，未调用外部模型。于 2026-12-26 09:50:54 UTC 开始。首词 Water18，尾词 River81。实算 `request.txt` 共 164343 字节、3784 行，SHA-256 为 `fdaa72ced97d0d4340e219b521546766c10ceba46f7066f7334de0d4ebf3fa2c`。
结束时间为 2026-12-26 09:51:56 UTC。
**通过本节点实现轮，无阻断。** 结论限于 Linux x86_64 私有来源、协作写者、受信宿主已确认的单份历史。身份为 Codex 新独立 agent B `/root/retire_impl_b`。未调用外部模型或其他评审方。
- 开始时间为 2026-12-26 09:52:41 UTC。卷首 Water18，卷尾 River81。
结束时间为 2026-12-26 09:53:41 UTC。
e09858eac1ff30566f57d83df42ce88be36a5d9a76d3274c717ddae7f795aefb  docs/baseline/harness/retirement.md
f2a3e766072675fb888286d4783944f93274d8972031e568819f2a2698123d78  docs/proposals/session-retirement.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
1ca709ca20721d68fba58e26742a5d57836779f97eb05c503818e5c746a9a108  docs/design/harness/11-queue.md
18dc2ce5b63b2e1dcab332ab963bc09a65af8bd2d926bcd67a0cc47719aaa2ee  docs/design/harness/13-release.md
6cd6581b9a7a03f4bdec37b5768f8e4ac911e96d8a41effd3f2303069645b904  docs/design/harness/14-retirement.md
f5314b602673c8489de2b81138b0dacfa97995fcd23f4f79da6fd3b82655ccea  src/harness/mod.rs
0da697402cbc3ed3ff8bf8d3836265e13743e4f305e050897d360780895c142e  src/harness/storage.rs
88730fe906b51b6743778ee178e15ed0ede015004a2eff3d2b69c2e1185acee5  src/harness/session/inputs.rs
5fa8d2ad64491244ca78e3d68d10106239b4373136f6d7c4f6564e3c2a696dd0  src/harness/storage/inputs.rs
a0260568b1d1c28203cc578be7ad0ea46ceb0723dd74cf9e2828c61bf6dbb1eb  src/harness/storage/discovery.rs
620b253c3d201dabcd43d21f9837e43185d776be60d666e11cab79c34d29e1b8  src/harness/storage/discovery/resume.rs
2009cf80288ec3231f4fb5c2d322728b4d822281528479c73c853cf718ef1e3d  src/harness/storage/discovery/retirement.rs
9809bbf83799f4449767dfc08b015733745e316b241b05ac0b6dc7353880f4d5  src/harness/storage/discovery/retirement/tests.rs
b88f45638ae54cbbf7fc129cdffb16e9fd6b1d7623806bfc8f665234e1f8fc6f  examples/retirement.rs
1878e55cf1dc70ff7934ba012b0f8f9ed0ee9ddd12208fa61d33811ff0eccc36  tests/retirement.rs
ec5892338f96ff1ab108947b7adaa56ae8396a6b33d8c852059007a154173c4d  src/harness/storage/identity.rs
21253877c77e8359319c669ca7f3740a302198fd3560995822195e946e1a533e  src/harness/storage/admission.rs
3ddcdf8c0c67eedb56bbfe7844fff2fe31de3d21c863518a62e3b7e69dccb0a0  src/harness/session/inputs/journal.rs
db0888498fcc6787894182608f192af28fd48cb12b5390706dce2167b822779a  src/harness/inspection.rs
fdaa72ced97d0d4340e219b521546766c10ceba46f7066f7334de0d4ebf3fa2c  request.txt
10e09d129de3f79ad51ba470e128a24e7e3ef62df88de59033c8089ff52059fb  agent-a.md
ebb5fd40f7cf16350e350f78462a8e0e0540c85f3b617005a0843ead102d40a0  agent-b.md
9dff33bb8688019c60f99983a98d61ee930230c9600ebbbc8f59dd3200fafc8a  results.txt
086cb7865fbfd9635cd3a5ab4be3aa35956ec96292ce32fb528c5ca2656880c8  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
bf761c1fb058561d508433c53def0a1cf3ce602b6d2128bf7c44c5b80c885ad7  patch.diff
7adbd4596046f964bec38ab483285303d33d6510b7c3e279ff7b23a8469d8ee3  verify.sha256
a82100b04fdddeb834690a1a219fec0b8a149bc9b3629834c5b7bcfa77b298e4  earlier.log
7edd9cb6e2df503c5f6e90c7854fe74d374970c4ccd44f5a2b72500e60e68d65  prototype.diff
```

独立 A 和 B 均通过。采纳 A 的预先选取及失联后仍须收尾、B 的首次提交竞争及释放旧视图建议。另用原送审 SDK 补验预先取得的快照保留原正文，接管返回 Stale，回执不变。32 轮两个不同请求同时提交，每轮仅一方成功，另一方重交冲突。原项不能再分支。仅追加 API 说明和示例中及时释放预览，主仓 7 项及示例复跑通过。补验的屏障位于调用起点，不能穷尽交错。

```text
8d21df58f5392b5386f339f35422b7bab98a41262e195b4260bece339663936e  pinned_selection.rs
add3e15512a54f4f04f5e21a214ebb8aecea168b3f527fd5f59919409829c6e1  supplement.log
5987a9a1add5187f25477a7135d930e1a76bd83c6841cbce4df7f39cf9b4dbad  comments.diff
ce05c7e08c552361564c2d949ef952302961aa8a9dc7d7524770593915d39837  src/harness/storage/discovery/retirement.rs
9c31a68e0d051cc82ab11f6f4ada760521891231a324fdc4dc17e6e2283a975e  examples/retirement.rs
```

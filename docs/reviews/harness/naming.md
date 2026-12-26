# H05 标题与可核实重试

[依据](../../baseline/harness/naming.md) · [提案](../../proposals/session-naming.md)

## D1

Codex 自评设计通过。以原会话操作而非文件名表示标题修订，既有日志规定的检查与重试机制承担冲突。三项独立测试和示例通过，见隔离 SDK。重试旧改名能取回原序号，不会覆盖后续名称或授予执行权。H04 为依赖中的临时替身。磁盘上原型未启用格式 3，不能用于正式数据。H04 及本轮设计均通过后，白盒补格式互斥、写失败、重开、状态限制与受影响的投影验证。

```text
Codex 新 agent `/root/discovery_a`，开始 2026-12-26 05:40:46 UTC。首词 Water18，尾词 River81。实算 request.txt SHA-256 `05bd34dcef4791fe0bdcc5fd5d6b9755e7ee889ef69e6e3c48c4da5cdb293efa`，66965 字节。全读 1–20、21–639、640–1200、1201–1770 行，按清单顺序逐块去掉额外换行验证 16/16 个摘要一致。覆盖现状、改名与发现提案、结案设计、Cargo、库入口、harness 及 discovery、inspection、session、settlement、storage、identity、契约测试、示例与结果。仅使用卷内材料，运行证据取自末块，未另行运行。
结束 2026-12-26 05:41:07 UTC。
/root/discovery_b · Codex 独立 agent。UTC 2026-12-26 05:41:41 起。
UTC 2026-12-26 05:42:01 完成。
cdb6a208340bc0ec9060d7ed22af7c5a1c216f08adffff4e0dbbf01455a5d5c4  docs/baseline/harness/naming.md
297b558e55db41d7c61eacfbb81bf06febcb86f62fddd9c6a61ede8b4c2b14cf  docs/proposals/session-naming.md
eddaa2abd660d5bfe9a0be23ab45d018180635bfa5fe6c49cf0f8c8685dceb15  docs/proposals/session-discovery.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
05bd34dcef4791fe0bdcc5fd5d6b9755e7ee889ef69e6e3c48c4da5cdb293efa  request.txt
befe2b9fe8dbc26166478bcf2e2c212a714e058ea1a2c36a16bac3c908691f6c  agent-a.md
29579d27def15435844d1b03a51337c9565b402ac39b86061e085edd52f51871  agent-b.md
5b9ae785b8ca30f2268ca1ee5f8e5d8259905ae507efce584243aad9052e4135  results.txt
424fcdef9b991a6db499b5816909417a2b9e7f7a071db4d94cb5ebbf305b73a3  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

两名评审均通过 D1。补充操作编号范围、旧历史可见、错误顺序和完整动作核对。正式版以 H04-I2 通过版本为基础。

## I1

Codex 自评通过。改名按空闲状态和预期修订检查，在相同操作上核对完整动作。容量预留不开放给改名。格式按出现的动作选择，版本损坏或伪造序号拒绝重演。验证失效写者、目录同步失败、旧摘要和已批准动作不能再发许可。服务重新装配只产生标题投影，模型历史不变。正式接管、在线改名和四端工作流仍待后续节点。

主仓严格 Clippy、91 项定向测试与示例，隔离 68 项与五个示例入口通过。首次补测误用了 SessionSnapshot 的 revision 方法，改为取上次真实回执序号。旧测试未知版本从 3 迁为 4，并补测格式 3 的拒绝与接纳。Web 仅验语法及文本输出路径，未计入 UI 实操。

```text
身份为 Codex 新 agent /root/batch_a，开始 UTC 2026-12-26 05:52:05。首尾校验词 Water18 / River81。实算 request.txt SHA-256 为 `23d12e723950c96ff92bb5aa838cdbf91fae5232b31d523952c0ab317fe47d75`。按路径与原始字节重新核算，27/27 个正文块与卷首摘要一致。
评审结束 UTC 2026-12-26 05:52:37
Codex 新建独立 agent /root/batch_b，未继承对话。
UTC 2026-12-26T05:52:10Z 至 2026-12-26T05:52:45Z。
cdb6a208340bc0ec9060d7ed22af7c5a1c216f08adffff4e0dbbf01455a5d5c4  docs/baseline/harness/naming.md
297b558e55db41d7c61eacfbb81bf06febcb86f62fddd9c6a61ede8b4c2b14cf  docs/proposals/session-naming.md
3f1484262b6b3e2eab9552bd1e665bbdb96efcaa36b672bbff5b1741ccdd9da9  docs/design/harness/08-naming.md
d4dc2beee20a175e99fc55fec00b16a0f269deec3878235d957a3fd14797d002  docs/design/harness/07-discovery.md
b75a3961de1ed1fb1636996d3df66142c07f3fd7a9fb67c55c21c2ba7e1c2542  docs/design/harness/06-settlement.md
7f44d6e1fbc19388f29b6ed520a7ff785f229d31ca735d96349d8364cd78edd4  src/harness/mod.rs
46cf2afa85534efe47ed8e657bcb4044d778657341f183e6ca254b4cd1417640  src/harness/session.rs
d5bd2262cd0c59d45c6426c5157f15c5386c725b51d8828c27c8e5f6f1ba0695  src/harness/session/naming.rs
0012877251418ea84dffaf9f4a598c86aed71ef60395bcc10c90a8da2fabd1da  src/harness/session/settlement.rs
42964e44777d23f57f873b0dcce5be112cc09acd5f57798db2bef982deabf06b  src/harness/storage.rs
3c133454b004b214972809d98cf23b114ea7d6fd73e41210b5f21cfbeaf4e320  src/harness/storage/discovery.rs
395e436da5d0f9f28dc6d4c92d3c83da766767062f97f8289d0ab73a581e38c0  src/harness/storage/identity.rs
160dbddc0aa711f9cd7b3e755225deefb318054272ed7c3955546d151d9bf719  src/harness/inspection.rs
606957e012feff9505b2bf0c07b352372228e45b6ecb1e202c6ac66b959b4500  src/harness/runtime.rs
5622a27a1cf15627974bf49046f0fa5390f355a74412d4a00a7af98546f82f4b  src/apphost/service.rs
67e12d7cb7ba69ea4daf04a06adbe99cd1e357c81261718644a58b63344dec76  src/terminal.rs
d83d4ab88bc718c7cdf92ff1ffa24d31783321df070c91be611b818806a72bbc  web/app.mjs
b63d4be975aef5abc11ef84695c4d4e25b6664e188904b752cc43e2ee30998eb  examples/session_name.rs
3bf1f52e633848f28aa20baf06c1f08b54e261e1d818f236b6f6c2f68fa2f077  tests/session_name.rs
2f0082ec0d439c647c386704bea97d498790b2770398fb763e15e1c20657d110  tests/session.rs
31cdfd6cc939ecdf2707b12fe3eff19031b0dc40346fcf6b575c44c11655019d  tests/apphost.rs
23d12e723950c96ff92bb5aa838cdbf91fae5232b31d523952c0ab317fe47d75  request.txt
ad8cbf2e30eaa5cc3b8fbb4efa2fdd524ec275b585036873a5ad43bf42f4627e  agent-a.md
aeeec6136bf1c15defe458df16b7664c26c383ae84e52d8066668e8171f91904  agent-b.md
20611c72212c0b9db6a16895ea49e61df83e6c14198655a5daf791cd440bbfd3  results.txt
26abc006c5e5c2004dde2517d01cdc3a971a38a5b6e31b4962ca951cf420f92a  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
0cb01ac4a34e579c7a2f310117a74e7dc0b18c75326bac8543292e4ac86f2714  first.log
7916caee57a01cf3ebdd3887bc69bba867f5cdb2728aa652bea4080b48d53d0d  version.diff
fc85450221383ffc4502a9e5a1c654ec938cfa008f3b503fc0c2916b3d7215f0  extra_name.rs
f1f3263b038d376ee5eef9064a83e34b336985d9782e39b84771709e14d9b6d8  extra.log
```

I1 两名独评均通过。按建议另用相同隔离源码补验三项。改名本身使编码从普通上限内越过 28 MiB 时拒绝且文件不变，标记失效后首个动作是改名时停止提交，正确摘要的格式 3 混入 Resolve 也报 Version。extra_name.rs 及 extra.log 为复审后附证。P07 的改名入口应分配与 user/ 区别的独立操作前缀，防止与输入编号冲突。

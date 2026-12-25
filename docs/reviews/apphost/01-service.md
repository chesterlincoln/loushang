# A01 · 客户端操作

## 设计自评

Codex 核查应用所有权、唯一写者、投影和重复请求。原型两个测试和示例、Clippy 通过。可信宿主才可接管，观察者只能读，旧客户端不能批准。应用保持运行时状态，正式版需要处理后台执行停止期间的交接、应答送达与待核实终态，持久日志重建操作索引。示例中的即时提案是内存模拟，真实调用需等待视图更新。

## A01-D1 送审清单（SHA-256）

```text
db3831cd9422c19a6bd4189201a745579d444a52f075eeaa5fb4a1b5ddef29be  docs/proposals/apphost.md
703bee9426daf12c8acb25aff7b08f80f3290c1f27ed469b96bb7379475351ec  /tmp/a01-api.rs
48a304330e40b76dc12e372f396f22fc63879e454cbbf01ba6b236fa2e2a2694  /tmp/ls-a01-d.txt
```

## A01-D2 送审清单（SHA-256）

```text
5136e6475724a64b14ee3c4b1341d03819081d780a65a425d45cd548e53c2194  /tmp/a01-tests.rs
48a304330e40b76dc12e372f396f22fc63879e454cbbf01ba6b236fa2e2a2694  /tmp/ls-a01-d.txt
```

D1 Kimi 认为符合内存原型范围，建议明确重复响应。D1 DeepSeek 要求补测试，D2 收到测试后确认覆盖。D2 Kimi 指出空迭代恒真、缺少实际记录计数。Codex 采纳，补充非空续读、游标、撤销后过期、拒绝与批准次数和重复投递后零新增。内存替身的 decision 是唯一可观测模拟动作。3 项、示例和 Clippy 通过。

## A01-D3 送审清单（SHA-256）

```text
c66aa6f1db2407c52b329d045f1a96c25d07f76a9410d0c32f3d1860a592c620  tests/apphost.rs
4068ce83a45b5be9575e5baae6468dd67a2e1226b0cee5cd7ce7643b2153d622  /tmp/ls-a01-d3.txt
```

D3 两方均核实重复决定、非空续读和取消结果。Codex 确认三方设计轮通过。正式版将内存即时返回换成异步状态，契约断言保持，等待真正的 Pending 或 Idle。

## 实现自评

Codex 用真实 Session、Agent、运行桥和离线模型验证 4 项及公开示例。原型的同步假设替换为等待已提交或待批状态，保留执行计数和隔离断言。审批受理与持久批准分开，stop 唤醒单次通道，shutdown 等待实际回收。同步视图读取磁盘有延迟，当前限本机小仓库。按实现、用例拆分复核。

## A01-owner 送审清单（SHA-256）

```text
ac81990bfb09accc9015983eca21a5e933effc2d04c083c11c7440bb616a9b9b  /tmp/ls-review-owner
```

## A01-control 送审清单（SHA-256）

```text
6c742ac18874d5f70b786875119fb836c1530f991abbf42b5b93f4713d7da79a  /tmp/ls-review-control
```

## A01-drive 送审清单（SHA-256）

```text
a1939218010e547d233d56cc16887141413ce8c77b98882d684789e0b24e97fb  /tmp/ls-review-drive
```

## A01-accept 送审清单（SHA-256）

```text
52fd523d53ff17cd0e56500b217bf156a31052bf83fffaece8c38cf184aabc70  /tmp/ls-review-accept
```

## A01-usage 送审清单（SHA-256）

```text
0b7b68aee294c2235c744429356dab494e8316007b4615458b1c3fe546f97073  /tmp/ls-review-usage
```

owner、drive 的 DeepSeek 和 Kimi 均要求实测停止、故障与待核实。control 的 DeepSeek 担心旧任务写入，Kimi 认可应答的授权与受理语义。Codex 核对单一 Worker 在运行中由后台任务持有，接管后仅已在途操作收尾，Stopping 禁止发送，旧客户端失权。将原 idle 槽改名 worker，在 Fault 时直接丢弃冻结实例，关闭中的视图不再显示写者，保留 Unresolved 的日志仅供核实。新增 I/O 失败、核实、关停等待及 Drop 不提前释放锁的测试。7 项、示例和 Clippy 通过。

## A01-finish 送审清单（SHA-256）

```text
40d8215a87c80af6efdd0b72c8fa4cc6283b57830d532ef91f0e03e617025b51  /tmp/ls-review-finish
```

## A01-fault 送审清单（SHA-256）

```text
5aa056b35b9312bf397642723040ef1d4d3b78fbe82b9f032239b9f81cdcbd7e  /tmp/ls-review-fault
```

## A01-take 送审清单（SHA-256）

```text
8448755c141afd64f2cf212f5981d755ac069719782c1990880bf36b8250e957  /tmp/ls-review-take
```

finish、take 两方认可收尾时的锁与写者更换。usage 认可外部调用，补充故障体验由终端和图形端验。fault 两方指出 Fault 与 Unresolved 的判定顺序不一致。accept 的 Kimi 建议实测竞争，DeepSeek 无阻断。Codex 采纳，优先冻结故障实例，新增并发交付同一操作和应答、真实副作用计数。8 项、公开示例和定向 Clippy 通过。复核这两处。

## A01-gate2 送审清单（SHA-256）

```text
495a045d534af555fa4c21efbc57c2b425e6e7d0bda04cdbec591701277ba882  /tmp/ls-review-gate2
```

## A01-concurrent 送审清单（SHA-256）

```text
6d681c93683517e94569209f1d5313a69693aaed3a62fbb84f9bf1717682c8f4  /tmp/ls-review-concurrent
```

gate2 两方同意故障优先级和拒绝行为。concurrent 的 Kimi 确认布尔受理和计数。DeepSeek 将 assert_ne 的两个 bool 误读为两个 ID。核对 send、approve 均返回 Result<bool, Error>，相异已保证一真一假。改为显式声明 [bool; 2] 并断言排序结果 [false, true] 便于复查，重跑 8 项、示例及 Clippy 通过。无语义变化。竞争交错仍可扩展长时间压力测试。两轮完成。

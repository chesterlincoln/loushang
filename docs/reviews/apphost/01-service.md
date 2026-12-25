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

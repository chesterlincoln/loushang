# Agent 01 循环评审

## 设计自评

Codex 用外部调用者的借阅场景验证独立 SDK，两轮完成一次查时，未引入领域工具依赖。产品需要拒绝可继续、未知停止和提交前不执行。宿主持有全部可恢复状态，借用式 run 避免并发重入。原型只用完整调用和两轮，3 项契约测试及示例通过。正式实现须验证流式错误、批次去重、取消与退出收尾，Host 在持久层承担会话范围去重，后续与 Harness 集成实测。

## Agent01-D 送审清单（SHA-256）

```text
c4ea41164718345853dbccfd16fee61f7fa5d8c8f1d4fdd3bdb3f2db856408d7  docs/proposals/agent-loop.md
bb0ff27f230cb34e7b3b7749cf2edee1a01d2bc931b43b485c013af315feae33  src/agent/mod.rs
67903fc27e3c4cf9c1d630548c33f95852fc3a6d3a826444ffc3ea3e146aace4  src/agent/prototype.rs
7a9a3a5f9106cba270cebc77b1be048999da25171e086a5c3aa66be2c62e2fe3  examples/agent.rs
efa633ad098f1f0ef417a0caafcd5af52b4a24babffd403a2685907a450ff72c  tests/agent.rs
aa078df7668c8814e10629852cbfd200e4c2f8bc5c59272de8b45387adeb3881  /tmp/ls-agent-D.txt
```

DeepSeek、Kimi 均确认两轮原型的整批预算、提交顺序、失败即停、计数及拒绝回传符合目标。Codex 同意，正式实现复验这三项并扩展流式、重复 ID、取消与异常测试。通过设计轮。

## 实现自评

Codex 检查了跨轮 ID 防重、批次预算、流式与完整调用分支、提交后再执行。已测中断不入历史、截断不当成功、取消时等待执行返回、未知与重复调用均停止。独立示例能用公开端口查询开门时间。6 项测试与示例通过。宿主需要协作取消，持久层原子去重和未知结果恢复要在 Harness 集成验收，示例限单次运行。

## Agent01-I 送审清单（SHA-256）

```text
55c4b6e5c82fdc5b04114800f505e483e1578b370e170c1d1e34ad0d75eada82  docs/proposals/agent-loop.md
a6a867d049199001f1e3f695211286ad9c8c00e843317806e227a612bb4734f2  src/agent/mod.rs
f8c1e9b8687b9c7ae88e88953940dc999d38b1652593321f8e444dc8186c6b49  src/agent/drive.rs
a2018592a7fa980e69e5d9f65b480e3ed7c11fc94f76a884a3a466a089fbf0c0  tests/agent.rs
7a9a3a5f9106cba270cebc77b1be048999da25171e086a5c3aa66be2c62e2fe3  examples/agent.rs
f068b6c45ac5366493c0a2f21bb79f119f4ed65636f02f80f0288bd9b09063dd  /tmp/ls-agent-I.txt
```

Agent01-I 的 Kimi 返回 HTTP 500。DeepSeek 认为第二个工具未知可能造成第一个工具已执行。Codex 核实到 AI 的 Assembly 先检查整批签名才返回，添加跨层混合批次反例，确认为 Protocol、零提交、零执行。拒绝重复实现同一校验，采纳回归建议。附 AI 装配证据复审，7 项通过。

## Agent01-I2 送审清单（SHA-256）

```text
55c4b6e5c82fdc5b04114800f505e483e1578b370e170c1d1e34ad0d75eada82  docs/proposals/agent-loop.md
a6a867d049199001f1e3f695211286ad9c8c00e843317806e227a612bb4734f2  src/agent/mod.rs
f8c1e9b8687b9c7ae88e88953940dc999d38b1652593321f8e444dc8186c6b49  src/agent/drive.rs
6cde73d9cb1a51d2718907a67b7e3288f95823bd3c5c540b7f6e557153156def  tests/agent.rs
7a9a3a5f9106cba270cebc77b1be048999da25171e086a5c3aa66be2c62e2fe3  examples/agent.rs
980e60bb196bd085d8b9dcfb6625a42e3eb3d8739137e422d3392265c118c8a8  /tmp/agent-boundary.txt
8441235ac9f7068e0f989aa600c50a0f947f3ebeac595166832c9085d2ebc660  /tmp/ls-agent-I2.txt
```

I2 中 Kimi 确认整批拦截成立，要求补跨 run 历史恢复、同批 ID 重复、停止、拒绝后新 ID 获准等证据。DeepSeek 指出适配器报告 Truncated 应保持一致。普通调用没有 schema 参数，标准截断原已成立，但自定义适配器能直接返回此错误，故统一映射。Codex 用两个新宿主验证仅恢复已提交消息即可继续，工具已拒绝时不能重用 ID。10 项均通过。磁盘重启、审批和跨进程原子性仍由 Harness 验证。

## Agent01-I3 送审清单（SHA-256）

```text
6ed6797ed5e37250eaa717b56fcbf2113b3f32613eef5800f5e373c2749dc86c  src/agent/drive.rs
346f15b72305719ee60b2dc68daf91a78522c26760857810aa5d09fb70ea3aa3  tests/agent.rs
b2c7327b688b07f44665ebae40171a4056079d713529c955b999acc613fcf2fa  /tmp/ls-agent-I3.txt
```

I3 中两方均确认提交、未知结果、跨 run 恢复和去重、拒绝后新提案、截断与执行中取消的测试通过。Codex 判定独立节点两轮完成。持久宿主、跨进程去重和交互显示按 V05–V08 继续复核。见[正式设计](../../design/agent/01-loop.md)。

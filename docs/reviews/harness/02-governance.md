# H02 · 运行时治理评审

## 设计自评

Codex 用便签拒绝示例核对产品、执行授权与回执。受信产品负责观察和执行前复核，交互层只提供本次决定。原型手工构造已提交的工具请求，三项测试验证批准、拒绝、重复、断线、版本变化、零期限、取消与未知结果。正式版需要在 Agent 循环内自动提交，核对模型绑定、上下文与操作去重，补真实超时和审批后取消。UI 回调不能阻塞提交，业务状态必须从日志恢复。

## H02-D 送审清单（SHA-256）

```text
ac3551851a7f8c458986d7efbb0faeb7df9418dee004f201b0aeb98d0e5388fa  docs/proposals/governance.md
8df79835158088c1bd9694b0b9b1c25680bbd87cec22db47d9f17a152071a4d0  src/harness/governance.rs
0a6cf088c8ba3f249a762d79c483bb3b17e9c65d2c6f8bf0893c523f4809c3b8  tests/governance.rs
0fdd54419afff638d96fcc27c8b553c890acf4d76e9f140479f08ff3e499e294  examples/governance.rs
c5f77b880497410f9b6322a7a90dac05c05950cfdb8d5ae912aed776631ab5e8  /tmp/ls-h02-d.txt
```

D1 Kimi 超时。DeepSeek 指出结果提交失败后未传达不确定性、并发漂移无提示，缺少时限和故障实测。Codex 采纳，结果写失败时旧写者冻结，通知重新打开核实，不能无条件写入中断覆盖可能已经落盘的结果。加入真实定时失效、取消后保留已完成结果、破坏目标路径导致结果提交失败并恢复的验证。5 项、示例和 Clippy 通过。

## H02-D2 送审清单（SHA-256）

```text
ac3551851a7f8c458986d7efbb0faeb7df9418dee004f201b0aeb98d0e5388fa  docs/proposals/governance.md
c9f61e3c0723bd0faeeade9cd080f3f97966732c1c192778716fe8282b150786  src/harness/governance.rs
b86d481c71a71e46a0237059de0a55e540379834a92f41634209e922497963f0  tests/governance.rs
0fdd54419afff638d96fcc27c8b553c890acf4d76e9f140479f08ff3e499e294  examples/governance.rs
17569d3b50f172e078bda0b232cc8b377edf8b80c387e93bd5972f1a472fb5b9  /tmp/ls-h02-d2.txt
```

D2 DeepSeek 指出模型调用 ID 与真实操作缺少绑定，断线和过期缺少关闭。Codex 采纳，在原型接入磁盘会话，键包含协议 ID、名称和参数，当前工具清单和批次顺序影响执行，审批失效落失败终态。换 ID 替代旧提案失败，新提案仍可单独申请。6 项、示例与 Clippy 通过，补充换名、换参、断开重启及历史键去重。

## H02-D3 送审清单（SHA-256）

```text
7087b06b249fcf1d94a5b6233300728db0fdf5bd706dc8b9dcac39758d41c1c9  docs/proposals/governance.md
d78217b11e559d301ab72a60cfa61af38c29c4949e16ebaef4a53533bb4b8b86  src/harness/governance.rs
67de4732bdaf3b849fde43d0d75de7e992576eaafe99a0a62365aeb4121c8651  tests/governance.rs
02c6d1151af56f97a0abffab99b833a089bf34aa0ceb8c6e710b10f46db7d86d  examples/governance.rs
bfaf1fb1f940a53d5297465136e0fbbb8c83462d6779e0b62d882ee4f6000ac6  /tmp/ls-h02-d3.txt
```

D2 Kimi 超时。D3 DeepSeek 指出缺少完整签名与代次、已撤工具未关闭和整数秒截断。Codex 补齐签名、revision、双时钟和失效关闭；不同 ID 不得抢占当前提案，同 ID 换名或换参关闭。新增 7 种变化与上限下限场景，全部 7 项、示例与 Clippy 通过。仅实现已提交工具的治理，Agent 的自动提交和装配留白盒。

## H02-D4a 送审清单（SHA-256）

```text
91a1fda9cbc1cb4ddfa0b4a67e71d0ba031f4a2ade6c4b4a8439f979bb0aced3  /tmp/ls-h02-policy.rs
5ff18f73984225a3520652010fef19a88799ea7014fbb4b0c973e705424158aa  /tmp/ls-h02-drift.rs
fbd6ab4a741b4a2aed4759b90a38229b68fc84695e11b99b10781091876d2756  /tmp/ls-h02-d4.txt
```

## H02-D4b 送审清单（SHA-256）

```text
f62f422bce11c0f47be6bdbe140540160468358f0f99d4b86e92d37fa96bce34  /tmp/h02-boundary.md
e8cddeaf3ad8a2ae2a6c8122cc9c3456eb910b947311e886fb13c886c01c8c5f  /tmp/ls-h02-tests.rs
9c37b283dfcf48023e7c92391f977ae7d83b7e459e528e5a6c83bc0524f3edc3  examples/governance.rs
fbd6ab4a741b4a2aed4759b90a38229b68fc84695e11b99b10781091876d2756  /tmp/ls-h02-d4.txt
```

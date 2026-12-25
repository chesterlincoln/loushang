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

D3、D4a Kimi 超时。D4b DeepSeek 和 Kimi 确认原型测试与示例符合范围。D4a DeepSeek 建议异 ID 终止当前轮，及根据 perform 的错误类型推断未生效。Codex 复核后保留契约。不同 ID 无权使正确请求失效，substituted_calls 测试明确覆盖。执行意图后不能从错误名推断外部副作用。确定的工具失败包括取消返回 failed=true，Err 表示没有可信结果，宁可核实。补充边界说明重新送审。

## H02-D5 送审清单（SHA-256）

```text
4fdcd528d5828c28cf044081260c9fbdcf61aabce966e89362aefd6570c5efbf  /tmp/h02-clarified.md
91a1fda9cbc1cb4ddfa0b4a67e71d0ba031f4a2ade6c4b4a8439f979bb0aced3  /tmp/ls-h02-policy.rs
fbd6ab4a741b4a2aed4759b90a38229b68fc84695e11b99b10781091876d2756  /tmp/ls-h02-d4.txt
```

D5 DeepSeek 判断不同 ID 会落入统一关闭分支。Codex 检查源代码的 return 与测试实测，异 ID 直接从 handle 返回，未执行下方的 Finish。替代请求被拒绝后正确请求可达审批并在断线后关闭，记录序号为 3、4。代码未改，提供原控制流、同版用例和执行输出核实。

## H02-ID 送审清单（SHA-256）

```text
385ffe2a228426793465161b83c7b52d2053331eb39da20fce601681ef6ccd71  /tmp/ls-h02-id.rs
fbd6ab4a741b4a2aed4759b90a38229b68fc84695e11b99b10781091876d2756  /tmp/ls-h02-d4.txt
```

ID 定向复核两方均核实错误 ID 不会关闭正确请求。Kimi 认可该行为，DeepSeek 主张改成关闭。Codex 按非当前 ID 无权关闭当前请求的既定规则保留，当前调用才接收终态。D5 Kimi 超时，按身份检查与提交时序拆分原材料。

## H02-D6a 送审清单（SHA-256）

```text
dd95631b1f69e7d79ef3a0ae2527f4343037c0832adf9ef228b99d26634955b4  /tmp/h02-id-src
d7eec1dd7336f8f354387866a548e4dfeab182f36d98e03fd1b25e4912efc41b  /tmp/h02-ok.txt
```

## H02-D6b 送审清单（SHA-256）

```text
13518d84020e35ac9b0c9f4bb7ba5671aff1fbd62bb75d0026e76a62b492af2d  /tmp/h02-confirm-src
4fdcd528d5828c28cf044081260c9fbdcf61aabce966e89362aefd6570c5efbf  /tmp/h02-clarified.md
d7eec1dd7336f8f354387866a548e4dfeab182f36d98e03fd1b25e4912efc41b  /tmp/h02-ok.txt
```

D6a 和 D6b 两方分别确认 ID、签名、代次、取消、提交与故障行为，无剩余设计阻断。Codex 同意进入正式循环装配。补当前拒绝及断线后不再执行的实际验证。

## 实现自评

Codex 确认模型绑定在 Begin 前核对、历史按需加入、拒绝作为失败结果回传、授权及工具返回先持久化再继续。9 项和两个示例及 Clippy 通过。重复原始 ID 跨重启拒绝，如厂商复用 ID 会显式中止。历史为可选摘录，令牌超限仍由提供方或应用策略决定。复用已审单项治理，按调度、时序与消费者分段审。

## H02-I1 送审清单（SHA-256）

```text
b20716ed2c7b9024712d582e193cedb9471ec4b53533c88d9441156b4cc1b6d0  /tmp/h02-runtime.rs
19715b8d3deacec809fb6cef61f8fa960a3b7a3c9a277247cb3b2011319fb414  /tmp/h02-runtime-ok
```

## H02-I2 送审清单（SHA-256）

```text
925104a904681232a2b82173afbfce9851efd5eeaecc99fd5f83ca15df0db591  /tmp/h02-runtime-tests.rs
c0ad9afc351dff0d5515c3574708b2608d64cd9b67904172a32300a188dc6eb0  examples/run.rs
19715b8d3deacec809fb6cef61f8fa960a3b7a3c9a277247cb3b2011319fb414  /tmp/h02-runtime-ok
```

## H02-I3 送审清单（SHA-256）

```text
8e8548111889c00ae1e502138a9bd57a4033fb7b4d327df94c770d55e7de56b7  /tmp/h02-effects.rs
19715b8d3deacec809fb6cef61f8fa960a3b7a3c9a277247cb3b2011319fb414  /tmp/h02-runtime-ok
```

I1 DeepSeek 建议跨轮允许重复 ID。Codex 对照已确认的会话级历史去重契约保留拒绝，匹配的是 SHA256 原始完整 ID，分隔点不截断含点 ID。I2 Kimi 认可，DeepSeek 将两份示例误作一次输出。分开注明入口，补 Adapter 入参配对和历史无调用断言。I3 DeepSeek 要求避免通知旧许可，Codex 将 committed 移到新鲜性和许可检查后；存储本就原子验证。I1 和 I3 Kimi 超时，拆分复核。9 项、两个示例、Clippy 再次通过。

## H02-driver 送审清单（SHA-256）

```text
d78e8363b35749201323eb58fa5f86ec9232f9cf0e835525fa4532f101038f0f  /tmp/ls-review-driver
```

## H02-notify 送审清单（SHA-256）

```text
5c9ac13f01bfd9552317bb57a577eb235b86f494975537f667a50fcb8862a161  /tmp/ls-review-notify
```

## H02-context 送审清单（SHA-256）

```text
96686c809c24f777019404c7fa9bf3957732f27dbf8e1b38d2f9c525172fa49e  /tmp/ls-review-context
```

driver 轮 DeepSeek 要求拒绝同批相同 ID。已核查 src/agent/drive.rs 在 host.commit 前对整批 seen.insert 失败直接中止，且 AI 校验阶段拒绝重复，未将同一检查重复下沉。context 与 notify 轮 DeepSeek 已确认配对、新鲜性和通知顺序。

## 结论

driver、notify、context 三份 Kimi 均确认。DeepSeek 检查的同批重复 ID 场景属于 Agent 与 AI 的已有前置条件，cargo test --frozen --test agent resumed_or_in_batch_duplicate_never_executes 已复跑通过。Codex 核对 9 项治理测试、run 与 governance 两份示例，三方评审无剩余阻断。[正式设计](../../design/harness/02-governance.md)记录历史策略和可信边界。

# AI 02 调用核心评审

## 设计自评

Codex 从产品与外部使用者视角实际跑通先流式问候、再结构化判断语言的示例，终态与增量分开，可只取最终答案。架构层将重试、记录和取消集中于一次逻辑调用，适配器与认证隔离。Rust 方面按 Clippy 反馈装箱历史回复，使用 From 简化调用。测试已覆盖七个场景，含记录拒绝、无效 schema、断流。原型一次性缓存，不证明异步时序。正式实现必须补齐交错块、重试界线、输入能力校验、背压中取消、用量与配对。业务对象调试输出不能用于追踪。

## AI02-D 送审清单（SHA-256）

```text
b84ae3ee8c886d1534550dd3f7d4eec78b35137894049b4e9a1c5a5a4e4174ff  docs/proposals/ai-invocation.md
ceee0b7fcc2c6b293b4ac72eba8ae7c054ebfe868867348b1c38bd4f263349ed  Cargo.toml
9b5dd5babd1ec50b2aeaedf216bb74901a7b35cee7265f65cfe0d290f25e068d  src/ai/invoke/mod.rs
f4160995fd061367c45470b5304fe119a294461d1fc296bd89f9a687a7d325b6  src/ai/invoke/prototype.rs
84ca61cf6f94e33817efd8aa621da13fe13ba37dcea8cd2fa6cce475dc0c5d7b  tests/invocation.rs
46fba77426b64bbd6c299cd5afc9494cc9562e0a4f9394ede5d26538fd55bd6e  examples/stream.rs
66c4cef24dee588c1fe33807c635b18f9b8c6ef4f1ffd8f08a0237a4d2e406c7  /tmp/ai02-D.txt
```

## 设计补充自评

Codex 对照上游协议矩阵发现需要显式区分可阻止发送的记录与只读结果通知。增加带默认实现的 finished，不要求普通使用者管理回调。通知过慢会影响调用者，约定接收方同步快速返回。成功与中断分别计数，8 项测试及流式、结构化示例和定向 Clippy 通过。替身只演示一次尝试的通知，不验证完整时序。

## AI02-D2 送审清单（SHA-256）

```text
b1bcb6466c138d3158f049b51a349e9d35fb9446510aaaed30cda71d769d39a4  docs/proposals/ai-invocation.md
2efbcd68fc551d207704ed03d31418420f0c0d720578a801aa5cbd3c4f336da1  src/ai/invoke/mod.rs
eed563e71f48ef061b6f7ca76a13e608171ea7de4ef997acace9ced9f9f3499b  src/ai/invoke/prototype.rs
a8240d3497478777bdacb63edb4ec4e686a92a6b1e6884d5446ddb678d39ee15  tests/invocation.rs
46fba77426b64bbd6c299cd5afc9494cc9562e0a4f9394ede5d26538fd55bd6e  examples/stream.rs
1d9b6be6d69ede0b3ace8817cdca8b657a91ad873ec02a3deef182cf3e9ce66b  /tmp/ai02-D2.txt
```

AI02-D 阶段 DeepSeek 与 Kimi 同意基本入口和原型边界，采纳补充真实 ID、截断、工具、背压与乱序异常验证的建议。AI02-D2 中 DeepSeek 指出结果回调过早。Codex 复查确认，先前结构化错误可能通知成功，预检失败也发通知。修订为首次准备成功才启动，仅在取终态或丢弃时通知。新增反例覆盖预检、无效结构化结果、丢弃和取消。9 项通过，示例与 Clippy 通过。此次定向复核只涉及结果通知和启动点，示例与 API 沿用 D2。

## AI02-D3 送审清单（SHA-256）

```text
96bdaf1d46f94999fa54d0396f802d293d9c31f71267307b5d4cd56db3282681  /tmp/ai02-D3-scope.txt
cc335864b719fbeee8d9481c759a90c1d9324ca5b828c3e14dcfd2d4ab93c065  src/ai/invoke/prototype.rs
45451d4b674393499cba8bb62f76a785a316dad2fee7eb01f15309ccf9fa4ddb  /tmp/ai02-D3.txt
```

D3 定向核验中 DeepSeek 担心记录失败未通知，指出错误时丢失用量。Codex 分别加入断言后，前者通过，后者失败。记录的问号只退出内部 async 块，仍返回带 Recording 的流，测试证明未发送并通知一次。采纳用量修复，已知用量独立于最终校验结果。区分读到用量后取消及读到首段后释放，10 项测试、示例及 Clippy 通过。原型只验证单份用量，字段合并与真实并发由实现验证。

## AI02-D4 送审清单（SHA-256）

```text
56c1cd2507fe6e46f4cd41e6cb5f3732f2550d2335affd0db85ef97711e87b1a  /tmp/ai02-D4-scope.txt
b87adddc767cd0711565ebb073e3dc014bc55d2383906dccf441757671411051  src/ai/invoke/prototype.rs
682412512b7d529b8f35cf8b271a6d5eb46058a69594eaa8288248b2ec67dd24  /tmp/ai02-D4.txt
```

补记 Kimi 在 D2 超时，D3 对同一回调契约重新审查，独立确认用量缺失。采纳保留用量与补断流测试建议。D4 中 DeepSeek 复查确认已修复。D2 的超时不计为通过。

D4 中 Kimi 也确认启动、记录失败、通知唯一与保留用量符合约定。采纳准备失败、缺适配器的预检和异步反例建议。Codex 核对两方和复验结果后确认设计轮通过，允许进入正式实现。

## 实现自评

Codex 按原契约实际验证了普通用户的完整、流式与结构化用法。运行时独占重试与终态，协议层只准备和发送。用户调用 finish 时排空队列，Drop 取消子令牌并中止生产任务，不能保证远端未执行。Rust 层对未开始、记录中和传输中取消分别检查。审查发现记录端可在同一次轮询内取消并返回成功，已在发送前复查并加回归。工具按索引装配，失败时不暴露已部分完成的调用。验证覆盖 18 个调用场景、5 个真实异步生命周期场景、13 个目录测试及三个示例。使用 sh scripts/check-ai.sh 验证，无公网调用。已知边界是依赖受信适配器快速返回，超时不抢占同步工作。按运行时、校验装配和公开 API 三组评审同一快照，合并判定。

## AI02-Ia 送审清单（SHA-256）

```text
c92d2ced6b5c53d8af9283147680583e49788e038bd1f8b7e650c358788d07b9  /tmp/ai02-boundary.txt
6343cf2b7e43d173d56c5428c2799f2fc909c012dfd621d80dc6153f57e334f1  src/ai/invoke/runtime.rs
41846f3ff4842f4c6a725b31996d81c82e856c93dede40dd5aaebd260e4a9227  tests/lifecycle.rs
be2a8f845e5dca9c769049ff1c86cc19729c81c76886afbfa2b16f1192515c8e  /tmp/ai02-I.txt
```

## AI02-Ib 送审清单（SHA-256）

```text
182a81a6ef51f2f4f57c6f1539790a8cd5eac5106d10af146cdcc04dcf0fc3a8  src/ai/invoke/validate.rs
ef74b41a44411f5315dc3f42a2d1b5463f45aa9e461334fee8872f96bf70a598  src/ai/invoke/assemble.rs
3372d956d8285839a364cdaee1b88674cc12077a49839b8ce2f620e53c1ae83a  /tmp/ai02-assembly-tests.txt
be2a8f845e5dca9c769049ff1c86cc19729c81c76886afbfa2b16f1192515c8e  /tmp/ai02-I.txt
```

## AI02-Ic 送审清单（SHA-256）

```text
14aed1504b7848558dbad054b1819750e14272580aa4b002a7f4f915b266e018  docs/proposals/ai-invocation.md
ceee0b7fcc2c6b293b4ac72eba8ae7c054ebfe868867348b1c38bd4f263349ed  Cargo.toml
0e34773b6b2ecb1e4322651b0414c27f562b75cce8608a1456ba0f5e2028c6d8  src/ai/invoke/mod.rs
46fba77426b64bbd6c299cd5afc9494cc9562e0a4f9394ede5d26538fd55bd6e  examples/stream.rs
376b02b4ac0d708dd7ab3e6a63833177a544785308cb0eefe56a92412aa3ac24  /tmp/ai02-example-tests.txt
eba5b3f78488d625cbc49fefb50390d954043fe5e6f7d3519b330bedfa33471a  scripts/check-ai.sh
03c0dae035e1f4b69007ce6ac70dc497c93423bb6b9e2cc83086a539773fb849  .github/workflows/rust.yml
be2a8f845e5dca9c769049ff1c86cc19729c81c76886afbfa2b16f1192515c8e  /tmp/ai02-I.txt
```

## 实现复验自评

DeepSeek 的 Ia 指出准备成功后同一时刻取消漏通知，测试实际复现收据计数 0，已将启动后取消统一交给任务和流确认。另一个关于结构化校验滞后的疑点经跨文件核实，Assembly 原已校验，完整入口却有一次多余的反序列化。改为持有同一份已校验结果，避免重复工作和时序歧义。Codex 复验通过 18+6 项和示例、Clippy。Ib 与 Ic 认可校验、组装、公开接口、工程及示例的基本覆盖。已采用提前拒绝与临时流取消测试。增量仅用于展示，Length 丢弃全部待执行调用，不撤回已经展示的片段。其他扩充负例和工具链固定在集成阶段评估。

## AI02-I2 送审清单（SHA-256）

```text
a8cfbf2e09b5a4676a8236ccadb8d50a52a1666272080a959b6ddbd823fee58a  /tmp/ai02-I2-changes.txt
5fb6ff6cb425afab39ca3b3230883c5f947c654b9a9811855eade54f3a21174c  /tmp/ai02-I2.txt
```

Kimi 在 Ia 独立指出了同一个取消缺口，Ic 无阻断。I2 复验后两方均确认结果仅一次且先校验再通知。Ib 的 Kimi 请求超时，将预检和装配按文件拆开复核，使用最新实现。Ic 所说的临时测试为 tests/invocation.rs 摘录，已纳入版本管理。

## AI02-Ib1 送审清单（SHA-256）

```text
182a81a6ef51f2f4f57c6f1539790a8cd5eac5106d10af146cdcc04dcf0fc3a8  src/ai/invoke/validate.rs
920be9d7dd88d4f1d51953c2f2b15a3e9484eecc9a22dd079086a247921c65c4  /tmp/ai02-validate-tests
5fb6ff6cb425afab39ca3b3230883c5f947c654b9a9811855eade54f3a21174c  /tmp/ai02-I2.txt
```

## AI02-Ib2 送审清单（SHA-256）

```text
d0a282980757fe88f6e9cf8549435a03672ef1c4c139e839fc6be8bbca4be279  src/ai/invoke/assemble.rs
410a898e676043ebe407d08376562b9a1e6653f59d6bc594de901e969bcfe970  /tmp/ai02-assemble-tests
5fb6ff6cb425afab39ca3b3230883c5f947c654b9a9811855eade54f3a21174c  /tmp/ai02-I2.txt
```

Ib1 的 Kimi 调用超时，保持相同材料重试。Ib2 中 DeepSeek 对同一用量字段多次出现应累加还是替换提出异议。上游 loushang-ai-streaming-semantics.md 明确按字段覆盖，与原契约一致，拒绝累加。将测试改名并增加重复字段，验证 input 10→10，output 2→5，reasoning 1→2，最终分别是 10、5、2。加入工具数与参数上限、历史重复 ID 反例。定向 20+6 项及示例检查通过。Codex 审查确认此次没有更改计费行为。

## AI02-Ib3 送审清单（SHA-256）

```text
d0a282980757fe88f6e9cf8549435a03672ef1c4c139e839fc6be8bbca4be279  src/ai/invoke/assemble.rs
ccfba75d3dc10e31531a193fe9ab996c6f2cca1940b3ee0049b68d273a28f4d5  /tmp/ai02-final-tests
68ed81d87c23556e40bab80afcf613aaa65a5ac1d37a75a023f2b16baa6fcbd3  /tmp/ai02-I3.txt
```

Ib1 原材料重试 Kimi 已返回无阻断，采纳重复调用 ID 补测。Ib2 的 Kimi 请求超时再试。Ib3 中 Kimi 同意按快照计算，DeepSeek 指出未知缓存量与零混用。Codex 按不可低估的原则采纳，只有协议明确无该类用量或明确为零时才可填零。新增缓存读写四种已知与未知组合，缺项时不给总价。以 24cd370f9 的独立源码副本覆盖本次正式调用文件，sh scripts/check-ai.sh 通过 3+11+21+6 项及三个示例。

## AI02-Ib4 送审清单（SHA-256）

```text
74f5201ae597ad7d56e6329bd49e1ddaf103eaf13ec2f02c91fbec47e0c9f28f  /tmp/ls-usage-04.txt
```

Ib2 原材料重试后 Kimi 确认组装与上限。Ib4 两方均认可语义，Kimi 对注册与金额断言提出异议。测试实际已注册，送审摘录漏掉属性行。Codex 核对按名运行输出，另加零成本分项、总金额及正数缺价断言。本次材料附完整属性行、模型单价与按名结果。

## AI02-Ib5 送审清单（SHA-256）

```text
1ea805177426ce89f0729300f83e1f56f2f2b8c3299ad9e4b57c9381d97e865a  /tmp/ls-usage-05.txt
```

## 验收结论

Ib5 首次 Kimi 返回 HTTP 500，同一材料重试后与 DeepSeek 均确认补充断言通过。Codex 核对所有分组与复验。AI02 的独立调用核心两轮通过，网络默认适配器在 AI03 检查。验证见[正式契约](../../design/ai/02-invocation.md)。完整 21 项调用测试与 6 项生命周期测试在版本库保留。后续可增加边界等值、并发压力与极端计价的回归覆盖。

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

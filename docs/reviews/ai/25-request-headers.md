# AI25 · 账号辅助头和请求关联

[现状](../../baseline/ai/request-headers.md) · [提案](../../proposals/ai-request-headers.md) · P01.2a、P01.2d、P01.3

原 SDK 编译新消费方式失败，见 AI25-D1/red.log。intermediate.log 为首次原型运行。最终测试使用 PrepareOnly 保证记录拒绝即使回归也不对外发送，回环使用合成认证信息。未经许可不读取任何账号文件。

## 设计 D1

基准 4b2c364d9，Codex 自评通过。以已绑定适配器提供定名附加头，避免目录和任意字段更改认证。账号只用于明确的内置 OAuth 路径，同名覆盖不能继承。请求标识为指定绑定的私有元数据，不推断幂等。对照检查预览、记录、监视、错误、回环头和取消前拒绝。正式实现补同一请求重试和预取消。隔离工程严格 Clippy、208 项及 request_headers 示例通过。

```text
# AI25-D1 独立评审 A · /root/ai25_d1_a
UTC 开始 2026-12-26 04:01:04
UTC 完成 2026-12-26 04:01:19
任务 /root/ai25_d1_b
开始 2026-12-26 04:01:08 UTC
完成 2026-12-26 04:01:21 UTC
e75275c5afeb90d9429e157b1e9c42f734c702dcf2c839df4650c8c1f29ea318  docs/baseline/ai/request-headers.md
2ab2040079819631274f50e1bc982b47732dd0ba0d3147c71ce21dc650a03570  docs/proposals/ai-request-headers.md
03bc2ee5c50c63ec9efebcf370748372e8e10fa2bc8ed72445703d508dc73cc3  request.txt
89c9f33fb12cc878598702d99cd727bdb4fddc780ac0096cec692938eeb2715f  agent-a.md
5147c08a7df3df99fe62be4a6145f855c09f790b2042ec6ff6bbcf7505de7300  agent-b.md
419bf02bc4f66dd5a1f97b8d682603c1e93397e8bc6441526917da362b270291  results.txt
a4ad4ef6a4ac3efe4fb57b6535937ec9be647d4cfa7222445f244934b8596e8f  patch.diff
9ebcea3fb69b3e25997c5397e135ca8c56f26427248fb9d61ce22ded0b134215  isolated.sha256
4f0fdb6492d34a6f4dedc7f917e7012fd977c585e4928f00e684042d3b6e1edb  prototype.rs
bbb71e749a4c349add84f29a1470a41d4f603a147ede56b0b4d93add9b0e8d60  more.rs
2ab2040079819631274f50e1bc982b47732dd0ba0d3147c71ce21dc650a03570  proposal.md
cd28afc94b3bb9e92477bcfbe3537d43963217459ea6a9e97842670ec4f35dfe  red.log
82c35b516b51c3663b146f5a1b829959db4c6721df237aa0292a895c8be609b6  intermediate.log
```

D1 三方明确通过。自评中的拒绝指 Recorder 主动阻止发送，预取消在正式实现补验。接受 A、B 对 503 重试实发与克隆适配器的建议，冻结对象和身份绑定分别说明。五文件已核对原型摘要。

## 实现 I1

基准 4b2c364d9。Codex 自评通过。身份头保留私有，预取消和主动拒绝不进入发送。回环验证 503 后再次成功时三项头值各自唯一且完全相同，Trace 不含合成标识。补充共享适配器的关联号约束及 AI24 建议的 Responses 类型和严格模式独立断言。格式、严格 Clippy、127 项针对性测试及示例通过。

```text
任务 /root/ai25_i1_a
UTC 开始 2026-12-26T04:02:28Z，完成 2026-12-26T04:02:43Z
任务 /root/ai25_i1_b，基准 4b2c364d9
UTC 开始 2026-12-26T04:02:32Z，完成 2026-12-26T04:02:46Z
4f0fdb6492d34a6f4dedc7f917e7012fd977c585e4928f00e684042d3b6e1edb  src/ai/http.rs
b995e1a6ed0eb57404c46aa7827b7ed4c385f0536a80301df580080d4294ebdd  src/ai/http/tests.rs
ff159c672e3d1b5eccb444877cbba850384533dc42f3459a0dcca4e349bd8434  src/ai/http/tests/outbound.rs
310b577b237869f167cba69e362d0a22dfacce1d4e575703dc7745bf30feef11  src/ai/http/tests/request_headers.rs
6cee45ee53302eead12cab2526ca0b6a31e90048e667e2a94f96fa2dfb0e5ec5  tests/request_headers.rs
bd5bc8354d783a5508dc92cbd761bad7f49a023375b5b13ecb91e7a07add6429  examples/request_headers.rs
e75275c5afeb90d9429e157b1e9c42f734c702dcf2c839df4650c8c1f29ea318  docs/baseline/ai/request-headers.md
2ab2040079819631274f50e1bc982b47732dd0ba0d3147c71ce21dc650a03570  docs/proposals/ai-request-headers.md
e48618db22c0385b65f9dfb88548628fafbde051c78da3a3c2beb83950e0b459  docs/design/ai/25-request-headers.md
6712ee877de79304fd1bec4eac81e8fa2291b0ff6b5a62afdff24f9565a2cb52  docs/design/ai/README.md
3b64ed824281f1cdf44cc9e5b29ae3f5ab2b12c8207f7c9ceacbcfc8228bac1d  scripts/check-ai.sh
344a53e98fe0682ef457397e3fdcea7530f354ab38b5ef63e45c13997e09efeb  request.txt
1654725e71780b3197798542d527eaa49c2db888bddd4a5c321937551d98d75b  agent-a.md
6a30be6ed3e242a50e8ce697e64cd5b553350be15b8fb26dcb8ab631f538752a  agent-b.md
4f6e9f0dd0db1601309aa95b7e506a33cd0d4f4f29988b9ac34c9818d9b1d778  results.txt
6155aa88575aa4e230dce435230d271c996716d8df5cca9216be36c0e23984a4  patch.diff
4f6e9f0dd0db1601309aa95b7e506a33cd0d4f4f29988b9ac34c9818d9b1d778  module.log
```

I1 三方五视角明确通过。A、B 均建议按提供商和端点选取测试模型，避免以后误选其他 OAuth 路线。按此建议在 SDK 集成复验时固定端点。SDK 已验账号辅助头与标识绑定，未证明宿主可选择真实账号或执行跨账号历史隔离。受信任的自定义 Adapter 仍负责其自身的认证和传输。

# P01.1 · AI05 端点声明

## AI05-D1 送审前自评

Codex 核对了上游字段与实际用户选择。两条候选具有相同区域与通道，证明两个标签不能取代端点身份。选择只读访问器，保留缺失，不新增默认值或独立授权来源。沿用同一来源内部的一致性规则，配置变化需重新绑定。原型从 d4ada1d11 目录 SDK 的三条固定记录扩充，断言与候选列表运行通过。适合作为查询契约，不证明正式解析。正式测试必须追加端点声明不一致、冲突、多层优先级、无效字符、重建和旧凭证负例。上层还须展示真实目的地。自评通过设计范围。

三方明确通过设计。2026-12-26 UTC，DeepSeek 01:00:20–01:00:50 同意，要求明确大小写与跨来源语义，建议验证不同声明仍歧义。Kimi 01:00:20–01:01:52 同意，建议注明仅为声明并同时显示来源与目的地。均采纳。标签变化时保留重新绑定检查，牺牲少量便利以保证凭证只用于完整授权的配置。实际运行示例不发请求。

AI05-D1 摘要如下。prototype.rs 是 d4ada1d11 原型的目录文件替换版，公开导出不变。测试和示例为归档版本。

```text
5d387a8de76da41151f3180a970a4fa101caa04ce0e0930b50d5a2a838adace5  docs/baseline/ai/endpoint.md
e221b72f506c6ea13bca41784f06bfb897f5222fb65f8e3fad7d0df705f8f18e  docs/proposals/ai-endpoint.md
eee1cda9d170b7dd4e2ed4e0119e4c1c07977bd95d99a954c4ae645005cd1e86  tests/endpoint_details.rs
594c008f708228ed298ed8e1ef20fdc8a12cc9b5509247b5ceb1f84c28be589b  examples/endpoint_details.rs
1a4a7ae3eb253aa53bf30f5c1475a77edc3b0a150b1e3401253d932731b6fd4a  request.txt
0b5bcc24ddcf64cf813ab044d2c39011405baa3691e8b7f2bcc44710601bcc7d  prototype.rs
6096cb76e73f09dfda98f79a97386473d5a7bc7091fdf1682cc60ea607f946e0  results.txt
7b52d8d8a1b6b75fce78f094d1e0cc341bb558d6140190355ad5bd9e39efa6be  deepseek.md
087d17a2d633939b384c92ef5d7e23fd6f271537a3e992702c3b49d4210dacd1  kimi.md
```

## AI05-I1 自评

原版本没有两个访问器，集成测试在编译阶段复现 E0599。正式版以私有 EndpointFacts 统一地址、协议和两个声明字段，约束相同来源的兄弟模型。分层、严格追加和单文件校验都比较同一组事实，不改变路由选择。缺失使用默认 None，显式 null 通过专用反序列化拒绝。全量 Model 相等性包含该组字段。Codex 复核正式契约通过，覆盖范围限只读 SDK。实际数据的 44 项独立逐条比对，相关 33 项测试及格式与针对性 Clippy 通过。示例运行列出两条真实声明的来源和地址，未向任何地址发出请求。使用者仍需通过宿主独立核实数据目的地。

### 结论

三方均明确通过 AI05-I1 的端点声明范围。DeepSeek 2026-12-26 01:03:54–01:04:18 UTC，Kimi 01:03:54–01:06:51 UTC 均确认同源约束、选择与传输不受影响，收到末标记。DeepSeek 建议示例另列未声明模型，保留同名候选的对比用法，缺失已由测试和文档演示。采纳 Kimi 建议，额外验证同一端点的跨层兄弟不继承声明，显式 null、布尔、数字和非法标签均返回 InvalidData。补丁基于 9523250ba。

```text
5d387a8de76da41151f3180a970a4fa101caa04ce0e0930b50d5a2a838adace5  docs/baseline/ai/endpoint.md
8cc7498699e3feea3d1e57611dc64ea62e467a655ff51e2fdf0c77cb625f52b7  docs/design/ai/05-endpoint.md
70eb8f75051fe01837e48f64ada1d87bfc1ef8cbf451edb35eea3d16752239d8  tests/endpoint_details.rs
adc206776a6aff69486b242d5524b736a2ed71c697d78339dbcc1e3be7afefe1  examples/endpoint_details.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
cee78ca2302aa596d8d3d5c1e370c1ed1c7735f09e289d56bf9988175b70694b  src/ai/catalog.rs
e1ff4279b59b34b755b5938e312925124897d6fe2cdadc1dae7006fe99ee948b  src/ai/catalog/load.rs
0c34f663774e616c4b316f5ee6547472d872eb714cd7fb1f678a2e3c73da93aa  src/ai/catalog/layers.rs
ad4399c1990f760b945f1bdb081e6cf3044e88196d79e42083644c5680fed62f  scripts/check-ai.sh
090f7148acc9a6e5b22b7a8ff9863966645b9a6d6d6bfeb5a63e7150f1cc10a9  request.txt
9f58b365f3e5d742210ec46f2b6e520c822b6a6ab2c9c8fa073633e064d81599  patch.diff
950cd12aa837d77d5e16206f5e54d149cf33c5d0ca66ba460e4c6d3784bdf492  results.txt
bcd6f58b4074053d1f63d3f17650ca2764c674eb130b85cc3d4f8ac76289d0de  deepseek.md
ab74bb5bc4a3ac155dadd7976aaaae3c585d8033dc43ffb1750eaf904468a008  kimi.md
65caae73b1fe6e1bbdb6b351d7c7ae60e3580a25ad600f4e52800e52d1319728  extra-check.rs
1d1518ca4f182f190852e9d4771962a6fdad4fe18ae363cc24b2919cf513f8bc  extra-check.log
```

分层构建的附加规模检查在 9523250ba 同版 AI 代码上独立运行，逆序输入 1000、5000、10000 个用户声明，各覆盖其中一半。校验数量与每个绑定来源，开发构建单次约 66、305、558 毫秒。计时只含目录构建，不是吞吐承诺。与本次端点字段扩展分开记录。

干净副本的首次 AI 脚本检查在编译集成测试时耗尽临时目录配额。清理本次独立验证的临时构建缓存，关闭调试信息和增量编译，限制 4 项并行重新执行。不改变测试和断言。

在独立的 9523250ba 副本加入本轮已审变更并从空构建目录运行 `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 sh scripts/check-ai.sh`，退出 0。81 项测试通过，7 个示例运行，live 无参数未连接服务。额外检查脚本和原始结果按本机归档摘要留存。

```text
2254e4d8f76866deac5dd808df3cf8a0ad04ae0e73010289790a2edb3abbde56  quota.log
c10428d83e44097a95fb33f2fc46ddfba9e0ff81a95231bb43644bb32ade7169  module.log
ea516fda689a0063730da982e3fdcabd9088e659c204ebac17ceeed88efcb9d3  ../AI04-I1/scale.rs
db7e916adc73942512ad400a77c4a78d346d1608451dc8c046a4b4703c7b2c2d  ../AI04-I1/scale.log
```

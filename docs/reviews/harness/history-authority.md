# HA03 · 谁能把旧问题交给当前账号

[现状](../../baseline/harness/history-authority.md) · [D1–D8 与 L1–L5](../../proposals/history-authority.md) · [回调前授权](../ai/attempt-guard.md)

**D3 待外评。** 作者与两名独立 Codex 分别签署单机、串行、合成授权与离线出口的限定方案。DeepSeek、Kimi 均无当前回执，见[恢复位置](../../STATUS.md#r2-恢复位置)。未批准正式实现。仓内把本地整改链接改成资料路径，并按独立评审 A 的意见将 D7 中未定义的 D1a、D2a、D4a 更正为 D1、D2、D4。归档保留原文，这些编辑下次送审时复核。

- D1 两位评审均否决。过代请求附带了接收方确认的实际路由变化。旧原型先判票过期，忽略变化，回切后还能把已排请求交给原端。D2 复现三个回调各一次和一次合成出口交付。未观察到交给新端。接受双方意见，先记真实变化，再判请求代次，保留更高优先级的待核实状态。未变化时，误投旧请求不冻结新会话。
- D2 原作者在归档前中断，由主 Codex 接续核对并自评。15 项及示例通过，含切换来源与账号、回切、重新确认、换代误投、原件核实、投影互斥与未知结果。两次变异触发目标断言。A、B 仍否决，原卷只列出旧入口回归的子模块摘要，不能审计其断言。撤回 D2 自评通过。
- D3 加入原构建的 134 行消费子模块及交集检查。按 77 件输入核对实跑快照，7 件消费者和 7 件 SDK 定制原文均在卷，另 63 件为原提交未改依赖。移除子模块的反例被拒绝。A、B 分别复算 64 件，确认普通和逐次记录入口的两轮消息内容与回调次数。补件没有改动实跑输入，未重跑。旧版 c1 零例从未用于签收。
- 采纳共同限制。确认授权后还需核对实际端点和账号，当前受信模拟记录器在构造时就持有获准原件。撤权时实验仍可二次进入 prepare，三类回调为 2、1、1。同步取消对照为 1、1、1。真实重试前必须接入并核实前置授权。不得用 [AI34](../ai/attempt-guard.md) 的独立结果抵销此处缺口。新增实验函数最高 9.1，原 start_inner 18.6 等仍超标。可信持久化、并发、真实传输、四端与恢复继续开放。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
4d0ec5122d56242e5b4753a74f736ca0275d9674d930107573fef9a4027ce967 HA03-D1/request.txt
a44b09de273900ca98386361e0a13569b846472890f86c8200abd4f666783e1c HA03-D1/manifest.txt
9ba74a11b6a9c6a7801a690255912edc4d9dc65bae9f353f131bc7d85b80d13e HA03-D1/self.md
e43094a7f0d90ad6dea2f8e2b89995434f9cae23d863961e7f818bc88e312079 HA03-D1/design-a.md
d56411497af77755c6b5dc40c67e5635c5972149737eadcb8a3ae7e59575902f HA03-D1/design-b.md
872cb6f618455b1087b4a827eab87c07732077afbe32c413f6a5a0701177b000 HA03-D2/request.txt
2e1c61a789cd398b5d406bc112bce1ce15b42bf2937e09925032adc9aa6eb889 HA03-D2/manifest.txt
f040ea58e5ec7e39c35c2a23eb8eb7d13168520481dd088f629486c8a5f00652 HA03-D2/self.md
cfcb0b62f7bfc82993a424c78d36e5420c1bc280b41f2df26be112e034e8a582 HA03-D2/design-a.md
addbf30f000ed8166a9682ccf9011b932c2bc12b06815a3eaeb1096b47246103 HA03-D2/design-b.md
ba333e26720131ae0e37659421e77c05f08b3e5a7aecd6aa2391c6ec9ca1bf34 HA03-D3/request.txt
c31da4846c4a14f14531ae3fad909a364fd1c148e8b12646049f61e9c4f9d9c0 HA03-D3/manifest.txt
fb1b1f2844b9dd033d7aa537901a1e4d794c9a7ddfba184d1d9446da2c4e645e HA03-D3/self.md
f30f1aa8228097ea4ef02dda33f7b3f8d9537b8af5d12fd45fc422f7f0baf859 HA03-D3/design-a.md
af816da484d76b8dcc862da0cce2141bd71c3e49abf5ebe0394f54d154c237de HA03-D3/design-b.md
```

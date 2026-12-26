# CP06 · 已批准写入与复测输入的归属

[现状](../../baseline/production/repair-binding.md) · [提案](../../proposals/repair-binding.md) · [F08 正式路径](../coverage.md#f08-修复结果的归属) · [台账](../README.md)

**设计未通过。** 作者 repair_binding，D1 独立 A73、B73 均否决，原作者结论撤回。D2 作者与独立 A77、B77 各自通过 RB1–RB7 的受信单链实验。两版均受外发审批限制，未送 DeepSeek、Kimi。未改正式 Coding，F08 仍阻断 P06 和任务 A。

- **第一版。** 三处干预均能识别为 Stale，首次核验遗漏两条实际路径。采纳 A73、B73。红对照和候选共用方法身份，旧预期值可能跨版本冒充有效证据。首次观察缺证仍会拟出下一条复测。D1 共 161 件，九组各 61 份输入。保留同版实验，不引用其作为跨版本证据。
- **复现与修订。** 在相同现场和原目录实际复现跨代 Verified 和两次取证错误后多出的审批。D2 区分方法代次。旧写者留下的三组记录由新读取者原地核对时均为 Incomplete，直接换绑定重开均拒绝。发布元数据或首次观察失败后各只有两项提案、两次批准、一次检查交接和一次写入。已写结果保留，重开为 Unavailable，不再提议复测。
- **判别力。** 无干预但未修好为 Changed，真正修复为 Verified。外部改变目标、对照或脚本，需重新核准独立诊断。即使诊断退出 0，现场与重开仍为 Stale。增加首次观察后、下一次计划前的漂移。两配置各 12 项，另有普通消费、误引上层与四处定向变异。主附卷合计 174 件、八组各 66 份输入，25 项最高 CRAP 显示 9.0。
- **采纳 A77、B77。** 旧驱动日志中的 retest 有时只表示第三项的退出值，不能用作检查资格。后续按真实目的和退出状态显示。补测默认拒绝、预取消、发布后与许可后取消、报告责任保全、暂时不可读恢复、检查器故障与真实项目失败。当前只核实已知命令的合成任务。不得将整组摘要解释为分项见证，或把诊断许可用作重试许可。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
8f2896cbbe1599c7862f4107a4c06497ad2937bc6598b468046c112c0faadb25 CP06-D1/request.txt
ff7606afedec331b7173d1bc35f5b9af01551e1532e6df32e4eb0aecbfaa48ce CP06-D1/ranges.txt
55b887472c17d65f68e1a257d10636d515ea666613dffe47bfcc7621aca1747a CP06-D1/self.md
8ff71a27d60b68795ecb505fa42de14142059f10f2d8365cd04f4491dce6b283 CP06-D1/design-a.md
fdb06bf6109a16ddb7283bf62974fe7a2e03f189e628c5dd402bb7c04199d70d CP06-D1/design-b.md
d44062c69e68d17e4a5394e8b2f6acd382603ed91ad79b5083101f361e89af08 CP06-D2/request.txt
b3fbe3395bd659eb1daaf6a1d1292a1a08a75e6b0c72db1c3a8a8fa8015198d8 CP06-D2/ranges.txt
187016107a39a3a62fff357d6fb70c4a0c4e9b18401efe43499ffafa8671a114 CP06-D2/dependencies.txt
98b32d8e13bf1748a7f6943cec00e367d03007e6934e8e5e3a36a5798fde897e CP06-D2/self.md
5594a77ad00053f51e673f18fc3e257c519cb1dc5686ea9ff6817ac573c70131 CP06-D2/design-a.md
d60b0988798828a466cfb76afd790ae98fd7a4b301653f0d5c4685487d95bef5 CP06-D2/design-b.md
```

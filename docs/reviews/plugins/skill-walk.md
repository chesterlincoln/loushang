# PL09 · 刷新中止后保住已发布技能组

[现状](../../baseline/plugins/skill-walk.md) · [W1–4](../../proposals/skill-walk.md) · [台账](../README.md)

设计未通过。作者 skill_walk 以 PL05-R1 对照 PL06 的隔离原型。独立 Codex A65、B65 否决 D1。作者修订后，A69、B69 与作者分别通过 D2 同步刷新设计。两版均因外发审批限制未送 DeepSeek 和 Kimi。尚未放行 PL06、PL07 或正式实现。

- **已生效的技能组。** 在稳定、独占的测试目录，原版与候选两种配置共运行 16 项契约测试、四次示例。逐个覆盖正常路径 32 处检查，分别注入取消、截止、拒绝，合计 384 次，均保留旧代。子目录变动最初被根级复核遮蔽，补入只改变子目录链接数的对照，分别检出子目录回访、根终核和深度变异。
- **单独的停止分支。** 接受两方共同否决。额度耗尽时还有一次专门检查。D1 只验证允许继续，未证明拒绝优先级。D2 仅新增受影响的十二项实跑，在相同预算下核对原样停止与报告不完整的区别。吞掉停止的变体被三项分别检出。旧票被当前用途拒绝后重新核准，回执与旧正文一致。恢复路径后重新检查不代表自动发布。
- **限制。** D2 保留 D1 的 78 件同版原文，两件更新并增加专项材料。九十三件和 337 条构建输入可按下列索引核对。原覆盖文件汇总与独立逐行统计有差异，专项只定位额度分支。宿主仍须复验真实主体、许可、撤权与资源上限。扫描器在接入 PL07、异步化或允许并发写者时重审 I/O、目录稳定性、阻塞和资源释放。未验证界面或产品使用。

逐项处置另见归档 `PL09-D2/disposition.md`，SHA-256 为 `d33e959af17dbfb1bcbbb8d91c9861b5e3395559892bf48bc4818a9b71b9164d`。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
e7281669e6e35629789da92770f814765aa6d82c20f358af0b4d4b55aff35bea PL09-D1/request.txt
d9178f746cea2081ef1bab70a1b9be9630049d84a43f63ae11120871d7ba5073 PL09-D1/mapping.tsv
7186f175d5a0af81d4953ffcbcff3beada1b9e5b84e028cf3030c5f4a72d7fd7 PL09-D1/self.md
1e5977cf14e076a39b41a579ad8d22f570415417b162927e8edd1b25c58a0363 PL09-D1/design-a.md
e601ebed1f558ea93d736898fbbba1aebc501ae4b140efec2fa34debde88b950 PL09-D1/design-b.md
4353749ded1813dd1cc7138048713246cd3098a961cab5b20842077f8cd6a426 PL09-D2/request.txt
d6399c6f4e0361ac815199097d7f308f6c4d4f8071c3c485f2035d40ced8044a PL09-D2/mapping.tsv
fbc021c8d6bb273cbca3dfe385cd8da4b2ce2ab15f40bd28f29529e43e9d47e0 PL09-D2/self.md
72b5d5e29e6a61e41fc392d0405473deafb1deec7108fabc67eb285f503d5ea4 PL09-D2/design-a.md
6b39394096717117933232c5fbb5ec83220f884f7432d2df24d65be9fb874ad6 PL09-D2/design-b.md
```

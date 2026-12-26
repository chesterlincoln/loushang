# HOST12 · 原地恢复一次已确认编辑

[现状](../../baseline/hosting/undo.md) · [单文件试验](../../proposals/undo.md) · [台账](../README.md)

设计未通过。作者 undo_files 自评，独立 Codex A56 限定通过、B56 否决。D2 由作者、A59、B59 分别通过受限 U1–U4a 及 U5 责任划分。两版均因外发审批限制未送 DeepSeek 与 Kimi。W-05、C-06 和正式实现保持开放。

- 采纳 B-H1、A-H2。模拟替换实际完成后才报错，D1 误报普通 I/O 错误并尝试清理。D2 仅在替换前清理。尝试替换后如缺失成功见证，一律返回 Unknown 并要求核对现场。五项反向注入分别核验实际文件、暂存名、Git 四层与调用顺序。相同的 Unknown 可能对应旧文或新文，禁止自动重试。
- 保持独占的原对象，及时关闭写句柄。早期脚本无法启动，错误为 ETXTBSY。修订后验证三次启动和两条释放路径。独立消费两种配置各 15 加 1 项与示例，另有两种编译拒绝、四项变异。LLVM 汇总命中 95/99，逐一行号 94/98，遗漏均为 publish.rs 的 10、25、26、37 行。最高 CRAP 8。未推断分支覆盖。
- 接受 A59、B59 所列边界。只验证稳定受信目录、单写者、单文件与可观察变化。Hosting 须补双向提交窗口竞争、见证失败、设备故障、目录与协作锁。Harness 与 Coding 须补审批、恢复、跨会话及撤销对检查结论的影响。多文件、创建后删除和四端实操继续按 U5 验收。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
1ac1fefa44a2d841a2ad3ce824023ca79e479027d5b4171af7528b1741490a99 HOST12-D1/request.txt
ad4ca56b13e88cba726c96d427d710ac2ac7d4ae6559100305935dff22f345ab HOST12-D1/manifest.txt
6d5356f36d6a0f2d433276d569ad03a9007b73e7c58d4e76f9e5f76ffd0895ef HOST12-D1/self.md
b2f22e49385faef11cc6f06f762d442a9737c02e81eaac5f2bb463cd3e81d399 HOST12-D1/design-a.md
418792a313246d808504517edce8117bfd126bed250418adfc8e9a0cdf09d047 HOST12-D1/design-b.md
e5d83d2d9bbfdb8df78192a5fc6e5eed5a1c4d75c3583b7fcaedc270b59da7f3 HOST12-D2/request.txt
ec8b8771818344cf954bcfe18feaa8b46c7afad93052f25de57b39e1ce2abab7 HOST12-D2/manifest.txt
d03874dd5a1d997f4327d8ca2e0a574bce101f156fab7d4beea49055f0ecf775 HOST12-D2/self.md
cba1889e90af4ced07db1da44966260c43e99f56c60bb1df45be96bfe0834735 HOST12-D2/design-a.md
f621885240c239e6b6101f9026039fce69f830e0ac9c8511ca9867e930bda7a3 HOST12-D2/design-b.md
```

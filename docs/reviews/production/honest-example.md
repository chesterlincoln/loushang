# CP05 · 示例退出、错误和清理

[现状](../../baseline/production/honest-example.md) · [设计](../../proposals/honest-example.md) · [修复凭据](repair-proof.md) · [台账](../README.md)

**设计未通过。** 作者为 Codex coding_example。D1 由独立评审 A62、B62 否决，D2 由新评审 A68、B68 否决，撤回对应作者通过判断。D3 作者及独立 A72、B72 分别通过 D01–D09 限定实验。三版均受外发审批限制，未送 DeepSeek 和 Kimi。未修改正式示例。C-04、F08 仍阻断。

1. **F06 反例。** 旧示例在检查隔离失败后仍进行写入，得到 Changed 且退出 0。候选在基线失败时停止，返回 1。受信临时宿主另行核对原文、差异、检查结果、结束与退出，两个普通配置均有成功对照。示例不能证明任意命令的实际启动、变更归属或独立验收。
2. **采纳 A62 和 B62。** 旧提示要求重开随即销毁的临时会话。明确无持久恢复，结果不明时停止，不指引用户执行无法完成的操作。持久产品须另验真实接管。
3. **采纳 A68 和 B68。** 同时出现业务失败和显示错误时，先保存前者，再追加后者。Begin 未确认和工具结果未知时也对完整夹具尝试一次现场报告。按实际已确认的终态决定可展示的工作结论，清理结果另计。响应 A68 对证据的建议，在构造工具请求时记录并断言精确入口序列。
4. **复验与限制。** D3 核对 104 项，两个配置各 11 项，另验沙箱、直接运行、16 项定向故障和三项变异。普通样本的 26 份覆盖记录身份匹配，Crapper 最高 8.0，Dryer 在 0.8 无候选。采纳 A72、B72 的范围限制。正式迁移前单独使审批预览写失败，检查未批准、未写入和错误次序。当前只核对该分支源码。终端文本比对依赖固定文案，清理证据限专属目录。SDK 内部隔离副本、长输出和辅助技术等另验。只列摘要的未变依赖不计全文覆盖。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
17e14eb5c12ee4dea7a5bc70adbc279aa970986582b43fff3d364ca16c220923 CP05-D1/request.txt
388f7547d89324595fb6dd793b4ada17fcea651933b975cdb6fe38dd33599fdf CP05-D1/manifest.txt
7c037e235e7b6f40ba54585d3d01209dad83b8de776191d892aa0f45faebdebd CP05-D1/self.md
e743958ea04048732ac5d41cb006828bd2154613aa569b62756940325f159445 CP05-D1/design-a.md
331c549852185e215b6e456ba786b69c768990da9cd931348af4de30f4ba16e1 CP05-D1/design-b.md
c5acd9bf5233c833192a33ea99a32faa9145d2b903e6524f4d8a012da717eb8a CP05-D2/request.txt
f65debaf81f9c28e1a504bac08c48ae4bdeaba92bcab7bea5b2ccfcead8d7655 CP05-D2/manifest.txt
0ebb9f156970eaeedfcdc299ec1ea37f920d7d1f68b792f480457ea52f46933f CP05-D2/self.md
8373b770bf959b4a6d1a54643c713542f4cccd863d3d5c8e0b58a406c6712cf2 CP05-D2/design-a.md
1301bdb62ae72a5c5eef6b37bc187c44c9a319c190eb0f2b676ffa0b2f9503eb CP05-D2/design-b.md
88f77a89728ed05e6fbec5bcc54db5bf0330118bbc6e5aea443fed644f5715a1 CP05-D3/request.txt
c77cea888197c407ce2e781f0b11ee0824c624c25a209074bbb79a087ddc3738 CP05-D3/manifest.txt
42ab43cb29ee822956d04c8a9de144d8c26746785a084b08a7a1da5b4754272e CP05-D3/self.md
65a444afd8914a185cbb43999b8d1b258f94c06b33d4ae44ce770fab26c9826e CP05-D3/design-a.md
c19ccf88bac3110061a12cdab7ffa5850df3681acffb0f11d6fed8f2937e9182 CP05-D3/design-b.md
```

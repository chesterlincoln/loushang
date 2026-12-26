# HR02 · 首条输入的身份与接管

[基线](../../baseline/harness/frozen-input.md) · [F1–F6](../../proposals/frozen-input.md) · [会话选择](resume.md) · [退役](retirement.md)

**设计轮未通过。** 当前仅认可受信单写者 SDK 的隔离试验。D3 作者与两名独立 Codex 均在该范围内通过，仍缺 DeepSeek、Kimi 各自的同版评审。三版均未发给外部模型，未启动正式实现。独立评审核对冻结的源码、验证过程与结果，没有另行运行。

## 问题与处置

- D1 的 39 件材料基于 b0d323872。实际在旧入口换历史策略仍返回原位置。新接口以完整绑定和原件去重，授权检查独立于历史。作者、A、B 初判在限定范围内成立。B 在跨卷检查时发现格式 5 已用于退役，撤回通过结论。采纳，整轮未通过。D1 原件和撤回回执同时保留。
- D2 的 50 件材料把退役、旧版读者、跨版本试验纳入同一卷。旧原型两个方向均复现 Corrupt。分支用例初次因未重扫取到 Invalid，补扫后才复现，不把夹具错误归因于实现。D2 保留 1–5，新增 6 和 7，活跃与退役统一分派。旧探针先错误期待查询返回空，按旧读取代码修为明确的 Version。原版旧读者识别 5，拒绝 6、7，三份日志均逐字节未变。13 项输入、1 项历史策略、7 项退役、9 项内部测试、示例及下游程序通过。未独立覆盖持有过期摘要调用旧版 preview 的路径。
- D2 作者只把接管前检查写为前置，示例却先 resume 再拒绝查阅。A、B 均指出可能已先写 Interrupt，否决并采纳。D3 第 2、31、43 件将预览、接管、回执查阅分开。拒绝接管与原文不符均不写，成功后核对唯一中断，之后拒绝查阅不再写。第 38、51 件实跑一项新增回归、示例、独立下游与定向 Clippy。
- D3 第 1–51 件审查后 A 要求证明测试沿用条件。补充 inputs.txt 逐项比较两版 SDK、下游、旧读者、锁文件和两份验证脚本。239 个路径中仅两个示例入口变化，均已复验。A 初次否决和补充通过均归档，B 独立核对同卷与同份清单后确认。此清单只证同版，不能将 239 个路径计作全文评审。

## 进入正式消费前

A、B 的剩余意见均采纳。第 31、43 件只演示新建的无分支根会话，分支须核全部祖先和外部检查点。第 18、24 件旧 Begin 和版本注释待实现时更新。第 7–9、21 件调用方仍使用旧入口、提示缓存或旧投影。Run 必须验证实际生效配置和当次授权，AppHost 不得按正文推断已提交，Coding 须重置上轮工作核验，导出只允许安全标签。正式汇合前复验跨轮、拒绝、失联与重开，不能宣称 H-01、产品交接或 UI 已验。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
49515bb1da65acc3d3cf10f3264b608d03eb8d69b1f3756c73ad6e2bccf04572 HR02-D1/request.txt
8e3a5e594f3b0264731938aef8c792f863914324a19195c278a66eadddf137af HR02-D1/self.md
3c5254f9ff2d0da3a978ceda3f8ac5c1f625671eee09d44786e66c7618960ee7 HR02-D1/design-a.md
48bc0ef3660b4961b59eddb6685080902f899008efd91dc16fda4e0d3c9651cd HR02-D1/design-b.md
d615f3a5fe5df33986a421ebb64d7c6051ec5d25e434f08c28eb1b7327f6a82a HR02-D1/integration-b.md
3009d0c7f38849c12b772011ca11bff9ac32bb9825e2118f22bfd911d30fd131 HR02-D2/request.txt
b11e302aa5284f8fcc0f20601d86b974411bcd2ee914c44ca482a4aa46609d36 HR02-D2/self.md
91d6bcf165a70c03391e53e9f6a3f39cff8527147cc8357dd75973ae20887cad HR02-D2/design-a.md
cc2d2beb7fefc8cae75516e26e3b99a16e9bdb4e7488429b293f75d9bdccea39 HR02-D2/design-b.md
ed18c5fdcea4b2b4d4a2e6a183b6a824b781514df8ab5b0de515d0f277c4ed6f HR02-D3/request.txt
0c6da593c422110b2acdc91be594a920968fa69ce6b044aee997c22c81656b8b HR02-D3/inputs.txt
099b70e050506bd3ff54f587b8fb1e5a61b23237823edb1ac69da0bd137cbdc2 HR02-D3/self.md
c76d6ce69f0edacd555aafa604945f00507aed187553f0e4fdba6158f7f4a2d2 HR02-D3/design-a.md
247afcc00c994ab3f5d587be30a58f1fd5823cd61f60144c2814e66d57824515 HR02-D3/design-extra-a.md
49c81ba25127b1868b4bd953643aa7c3b38ecdbfb088f8911d6a8c168cb45ff0 HR02-D3/design-b.md
```

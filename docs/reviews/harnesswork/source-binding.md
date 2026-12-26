# HW08 · 核实工作交接引用的原始输入

[现状](../../baseline/harnesswork/source-binding.md) · [候选](../../proposals/work-source-binding.md) · [台账](../README.md)

设计未通过。作者 ledger_binding 自评后，独立 Codex A61 与 B61 均否决 D1。D2 由作者、A64 与 B64 分别通过无执行尝试的单工作只读设计。两版均因外发审批限制未送 DeepSeek 和 Kimi，正式实现与 H-07 仍开放。

- **观察者如何复核。** 受信宿主独立保存原工作、冻结受理及完整交接清单。释放读者与原会话样本，再从工作和会话库重读，按原位置取 Begin。分别用两份独立会话和第二份为第一份分支的配置，包含暂停、恢复、取消与终局。取消证明来自受控夹具，核对不授予执行权。
- **否决与修复。** D1 截断到首项只删除末项，无法发现只查最近一次交接的缺陷。历史不符时取样回调仅返回拒绝，不能排除曾被错误调用。两项均采纳。D2 双配置各十测与示例，保留末项、同位置重命名、标识可用范围及预检拒绝零回调分别核实。此前漏掉的三种人工故障均被发现，受影响的 Mutator 第 2、5、6 项也按预期被检出。未发现原适配器实际接纳缺项。零回调仅针对 verify 内部，宿主可能提前读取样本。
- **质量与复现。** D2 的十一份本轮及五份历史清单共核对 769 项。适配器 LLVM 汇总 86/86，按唯一行号为 84/84，最高 CRAP 8，Dryer 无 0.8 以上候选。沿用旧上层误引拒绝，不推断分支全覆盖。采纳 A64 勘误。复现后还要采集覆盖时，先用 `python3 -Bu verify.py replay candidate > replay.log 2>&1` 保留同名日志。正常退出后再准备工具并执行 `sh capture.sh replay`。
- **适用限制。** B64 建议的同一分支第二次 Begin 和更多祖先由工作层在正式实现或修改映射前补测。内存原关联不能证明进程重启后能独立定位原库。宿主负责稳定取样、跨库授权、预算、撤权与发布前复查。混合执行报告、重规划、异主体核验、目标恢复与产品交付仍待完成。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
37465e9d858b1bd16c7b01944c14fca41a586ddb30de67965ef4c672182670b0 HW08-D1/request.txt
149b71df0e5edf6fe36738ab12b6af1d5eda8c565b6103104be67a588abf9e59 HW08-D1/manifest.txt
ffe430ced8deb31942c6c7c8ce85e9d7b16e89d8916afa62d0fc5e1ff142a56a HW08-D1/self.md
85b7d8a8fc2a63af873c1a7838b422c35b75ce3d2dd05d7d43063bcc3f94d4e2 HW08-D1/design-a.md
ba6213e1df22be0f692afa8399a1325beca16b0086f7bbb5f7c3f287df39e442 HW08-D1/design-b.md
04e632f6755f7164faf4c5f3344e29edb51ba04444e41467ca0bea1a86068e10 HW08-D2/request.txt
dedd7ef3074471ef76e9424ae04186d2dbce214c3eb136803a6a2c0cb7a21507 HW08-D2/manifest.txt
1cfdf8cb04587c46df0f83d12df15adcb97c2faab3160490efae7e6478221721 HW08-D2/self.md
a2d19d2e6cf2f51ed0f58d62058d632b5fc9b73a24560a40d95686cbd45850f8 HW08-D2/design-a.md
ab2b22823db7ffcdd65ae54515b8670d232b163c810730c2051aa2c6782096d3 HW08-D2/design-b.md
```

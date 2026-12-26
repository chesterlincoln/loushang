# AP04 · 在执行期间读取已确认进展

[上游与旧行为](../../baseline/apphost/live-projection.md) · [外部观察契约](../../proposals/live-projection.md) · [重新订阅](subscription.md)

2026-12-26 UTC，SDK 取自 54064c4df。**设计两轮均未通过。** 外送审批限制下未送 DeepSeek 和 Kimi，未启动正式实现。旧 Client.work 在执行中仍不能承担进度读取。APP-03、APP-04、受管部署与四端均开放。

## D1　进度缺失与异常隔离

原 SDK 在首个工具结果已写到第六条时，运行中仍给出空方法、零起点和 Open。另一个对照中，首次投影异常使其他读取、取消、接管与关停不可用。受信单会话原型独立读取 Session::inspect 及服务版本，避免在服务控制锁内执行外部投影。两配置各五项与示例通过。作者 subscription_author 与 design_a80 初评通过，design_b80 否决。采纳 B 的阻断和 A 的错误分类意见。旧时间工具把可确定的未执行也上报为未知，导致冻结。D2 用同一套新测试复现批准后取消与工具名错误的两次误冻，作者撤回 D1 通过。

## D2　保留已知失败与未知效果的区别

将确定未执行收口到同步结果，未知效果由独立替身模拟。已知失败返回可核对的失败结果，未决仍阻止继续。核对首个待批时的 Open、两次成功、运行中读取、延迟投影和观察者异常。两种初态各九测一例，误引上层被拒，四个定向变异检出。保留首次缺模块、脚本及三次度量失败记录。Dryer 无候选，Crapper 可解释范围内最高 6.0。stamp 两实例的 DA 为 26/26，行汇总为 25/26，异步 perform 只有端点证据，不作完整覆盖结论。

作者、design_a84、design_b84 仅通过 P1–5 的受信本机读取原型。采纳两方对有限重读与失配处理的限制。磁盘领先、服务错误、发布后丢确认与关停重开仍需实际注入。单写者与绝对路径不足以证明范围，宿主接入前核实授权、祖先和历史身份。离线计数器在同一进程内复用，不能证明跨进程重开。控制回路隔离也未处理恶意投影、异常钩子泄露、资源耗尽和大历史尾延迟。时间工具的成功计数不可泛化为多工具履约。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
3d293257d3a394576f57da5c5afb0f15a3b8f6f38a77a4cebeab013f25397fc9 AP04-D1/request.txt
d4e1fa91e56442be60e03f747b3ce54621fba6b62c928bd0fe0c330fbd015daa AP04-D1/inputs.txt
5bd15631249c6af6ba08b22f784dd513b6fad70f5bae756a78c7c47f169842c6 AP04-D1/self.md
549ad6812b66916ccbeadbaa7a2d6b36d76279dbaebf95ad4150d93f3a524033 AP04-D1/design-a.md
91e15078e34bb5e4945c9e0304658c4ef594dcb23cf2387f6e57615b1af00161 AP04-D1/design-b.md
9d46b44dc3c9b4fb11a3fc553960b48c3327297f401f655c67409f2bfc290772 AP04-D2/request.txt
6e900599efc5da63d2dc2c840e66eb60423f508206e0f336514b54ef100a1866 AP04-D2/inputs.txt
71d965ffc159d0b838389b1612d02a5dd6e97c872b8ed8c3db8d2ad01f31d9dd AP04-D2/self.md
4f110f9a3e76a49ea500c7b86572322b5ee42ba33c5d67432d600bf1007a5947 AP04-D2/design-a.md
2de76f64b64b602fb8c3699e5632a5c08d9ae7ff57a519a36ce8c7f3527fc9e7 AP04-D2/design-b.md
```

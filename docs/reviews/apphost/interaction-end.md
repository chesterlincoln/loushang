# AP06 · 本地交互结束判定

[现状](../../baseline/apphost/interaction-end.md) · [查询契约](../../proposals/interaction-end.md) · [HOST09 私有状态](../hosting/private-state.md)

## D1 设计限定通过

2026-12-27 UTC。上游 lane/gui 0ab5bc1c26d9。R2/AP06-D1 的 ranges.txt 按 01–17 全行登记，含基线、E1–4、PS3、现有 Rust 接口、内存原型、测试、示例、失败修正及复验。作者、独立 design_a99 和 design_b99、DeepSeek 和 Kimi 分别审查五类角色、整体与局部架构、质量和独立消费。限本机单会话交互判定的设计和内存验证，无真实界面结论。

- 初稿丢弃宿主后旧写主仍能得到 Ready。red.log 记录失败，改由宿主关闭时使原句柄失效。green.log 的三项验证通过，覆盖阶段、工作投影、同文案不同结果、控制权和收尾。
- DeepSeek 首次未见独立尾标，记为未通过。核对完整原件末行确有 End Leaf87，复送同一原件要求逐件确认，complete-02 覆盖 01–17 后明确限定通过。保留两次记录。Kimi full-01 核对同版范围通过。
- L1 采纳独立评审对锁与时序的意见。AppHost 实施须在真实写主、锁、绑定及工作投影上验证错误优先序、关闭叠加交权、阶段变化与返回前失效。内存场景可直接赋值，仅适合验证状态映射。正式接口沿用已有不可穷举的 Error，新结果也不可穷举。
- L2 采纳三方对示例及交互的意见。实施示例应从实际读取获得游标，完整结束与未完成分别验证。消费端先停止接收、等待在途操作，再读结果。查询成功、失败都要关停，核对迟到、失联、未决、Busy 和 Unknown，不凭业务成功提升释放结论。
- L3 由应用与客户端负责人在实施轮分别验证替换宿主、工具检查、真实退出及各端实操。D1 不证明部署、交付签收或跨进程协议。实施与最终验收仍开放。

按 R2 根目录和下列摘要查阅每份回执。请求的外层提示、时间及完整摘要另见 AP06-D1/mcp/index.md。

```text
b5bf784fd18151ef6a1fb40224e2d93ac184f44db8e11a634ebca5955cff77ba  AP06-D1/request.txt
b8bccd5282fb0478d0b395c39091ff3c2cd3e516d895ca5ea3deca095c048747  AP06-D1/self.md
941bf3058539b372db6bede870b0f0eaf8be946aad2ae6177455f35bc3924364  AP06-D1/design-a.md
02bae12507f8dc5be5b4ff4c2ff4aea3c996888969229f31e33a5079280841da  AP06-D1/design-b.md
b3ac957a1c24b307d55fecd625b335518c85af2f645ca4c4adb7e59b5bce564e  AP06-D1/mcp/complete-02-deepseek.md
dda9c66685fc2961dbd6dd3e9075d36690d69f3a31e44028d91c42f402edc863  AP06-D1/mcp/full-01-deepseek.md
579dfd1ebdddd3a0559dddc244d6a757b3dbe5f7e5913d5042b77ae755f2d486  AP06-D1/mcp/full-01-kimi.md
```

## AP06-I1 退出接线未通过

2026-12-27 UTC。见[联合实施原卷和回执](local-binding.md)。作者、service_a126、service_b126 原先限定通过交互判定。DeepSeek 和 Kimi 均认可 E1、E2 的查询，但否决 E3。接受外评意见，撤回整项自评通过。退出契约规定了正常退出、业务未完成和错误的不同状态，四端必须真正消费，不能用示例替代。I2 在隔离树修正 CLI、TUI、Web、桌面窗口的时序、查询与收尾，保留真实终端和 GTK 证据，仍待复审。

关于 E-I3，四份独立意见均支持保留单次穷举的文本与类型对应关系。接受 Kimi 补测建议，对全部动作逐一检查，保留读与拒绝同文的回放。CRAP 12 仍作为明确的局部偏差披露，修改显示语义或新增动作时由 AppHost 维护者重验。

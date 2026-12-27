# AP08 · 受管会话从哪里取得模型调用权

[候选契约](../../proposals/guarded-turn.md) · [本地复核](../../proposals/local-binding.md) · [模型传输](../../design/ai/03-transport.md)

## 要保护的任务

宿主已为一次工作选定账号、模型、目录和可交付内容。用户提交后，服务可能在读取历史、准备正文、等待记录确认、退避或发送中途失去资格。换回同名目录也不能复用原许可。启动时没有可逐次控制的发送路径，应在发放服务前拒绝。已经送出的内容可能留在远端，恢复者必须能区分本地记录与送达。

## Python 基准

lane/gui 提交 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。只核对 docs/internals 中的设计和契约。strategy/strategy.md 5–17 要求工作可治理、可核验。glossary/loushang-product.md 85–95、architecture/architecture-overview.md 25–26、92–94 和 architecture/subsystem.md 33–38、145–149 把产品运行绑定交给宿主。architecture/appservice/README.md 26–60 区分控制权、执行所有权和原有责任，不能用后来的控制者续借先前批准。architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md 40–52 将唯一循环留在 Agent。architecture/ai/loushang-ai-provider-adapter-strategy.md 59–74 把协议交给适配器。这些材料未指定 Rust 的环境回退、受管入口或回调错误。这里提出 Rust 的本地限制，不推定两版已实现同一协议。

## Rust 基准和缺口

提交 4f68eff89f33287488e0c53bf85955000d83563a。src/apphost/service.rs 118–171、240–256 的 open 先验模型、再验状态，接收 Idle 和 Unresolved，回放日志后保存 Turn，后台按任务换取消令牌。src/launcher.rs 156–173、278–286 只有练习显式选 Local，普通路径检查环境以提示缺失密钥，保留默认适配器选项，两者均走 open，未装 trace。受管方案见 [AP07](../../proposals/local-binding.md) G1–3 和 [HOST09](../../proposals/private-state.md) PS3b，后者只承诺离线练习。真实受管启动器仍须明确授权与装配，不能假定普通启动器已经满足条件。

src/harness/runtime.rs 17–31、219–254 允许空适配器并复制记录器、跟踪和适配器。src/ai/invoke/runtime.rs 306–356 在首次准备前才为 None 构造默认传输。src/ai/http.rs 66–92 的 from_env 仅 AI 内部可见，读环境并核对地址。AppHost 无法在该默认对象每次 prepare 和 send 前阻断，复制凭证选择逻辑又会引入第二套规则。runtime.rs 225–303 显示重试重新准备，记录完成后才进入发送，阶段跟踪先于相应实际动作。只守住第一次采样或记录器都留有空窗。

沿用当前 AI15、AI16、AI27 和 Harness 的契约。AI34 未通过，本设计不要求它提供新接口。没有改动 SDK，也没有提出历史迁移、远程撤回或新产品授权。

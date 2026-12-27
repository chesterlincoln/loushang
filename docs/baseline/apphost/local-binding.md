# AP07 · 本地服务的运行条件由谁维护

[契约](../../proposals/local-binding.md) · [应用服务](../../design/apphost/01-service.md) · [私有状态](../../proposals/private-state.md)

基准为 lane/gui 的 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，仅核对 docs/internals。strategy/strategy.md 第 3–17 行要求工作可验证、可持续交付。glossary/loushang-product.md 第 85–95 行、architecture/architecture-overview.md 第 25、92–94 行、architecture/subsystem.md 第 33–38、145–149 行将运行绑定和生命周期交给宿主，应用服务保持产品中立。architecture/appservice/README.md 第 22–62 行描述控制、执行、撤权及产品就绪条件。原控制代次失效不能复用借用的审批，已受理的普通工作仍须由原持有者结清。没有规定 Rust 本地目录或馆藏时段的核对方法。

Rust 基准 9a7a653fac1013c0840580aa747c36f92f447277。scripts/check-layers.sh 的 reading_room 仅引入 AI、Agent、Foundation、Harness 和 AppHost。把 Linux 工作区目录类型写入服务会迫使非文件产品也带入 Hosting。HOST09-D7 PS3b 的临时夹具只演示作用位置。保留旧入口，给受信装配者一个只能拒绝新操作的检查入口。插件不能持有该入口或自行声明条件有效。

首个消费者是受管本地会话。目录失效后必须停止读取、审批和交付，交还后观察者不得占住宿主目录。src/harness/governance.rs 第 133–151、335–363 行先提交结果后通知，runtime.rs 第 279–291 行还要写入后续上下文。执行后失效时用户需要辨认哪些结果尚待核实，哪些已经落账，只是当前端不能查看。两者都不能重放效果。现有应用服务的非受管视图在关停后仍可读，见 src/apphost/mod.rs 第 96–118 行。正常结束另遵守 [AP06](../../proposals/interaction-end.md)。

第二种消费者在内存中维护馆藏访问时段。闭馆到下次开馆之间可能无人调用。仅判断当前是否开馆，旧观察者会在次日读到内容，原写主也会通过检查。要求原时段一旦结束就永久失效，新开馆须重新取得资格。此场景用于检验替换与封装，不增加新的产品或部署模式。

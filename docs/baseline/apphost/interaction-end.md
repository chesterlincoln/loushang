# AP06 · 交互结束时读取什么

[设计](../../proposals/interaction-end.md) · [应用服务](../../design/apphost/01-service.md) · [私有目录与四端退出](../../proposals/private-state.md)

核对 lane/gui 的 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，仅读 docs/internals。strategy/strategy.md 与 glossary/loushang-product.md 划分平台、产品和能力，architecture/architecture-overview.md 第 25、92–94、216 行起与 subsystem.md 将装配和服务语义分开。architecture/appservice/README.md 第 12–28 行将客户端、控制权和执行归属交给应用服务。上述文档未规定本地四端进程退出码。未从 Python 的实现、测试或示例推断规则。

Rust 的独立需求来自 HOST09 的 PS3 和当前应用服务。失去写权不能再代表新写主交互结束。等待审批、尚未核验改动和已停止均不能以正常退出掩盖。现有 CLI 根据中文状态文本判断，Web 和桌面曾只按监听是否正常停止判断。D7 已验证后一问题的复现与修正，仍需消除文案耦合。不能单看 Idle，因为停止或模型报错也会回到 Idle。会话结束、发出检查收据和产品交付各有依据。

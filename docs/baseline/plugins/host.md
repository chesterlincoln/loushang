# PL02-H · 只读扩展从批准到使用

[装配依据](assembly.md) · [黑盒提案](../../proposals/plugin-host.md) · [评审](../../reviews/plugins/host.md) · [工作反例](../system/practice.md)

## 责任与现状

再次核对指定工作树 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。延续 PL01/PL02 基线的战略、术语与架构分工。只看设计和公开协议，未参考 Python 实现、测试或示例。以下路径相对 `docs/internals/architecture/harness`。

- `plugin/plugin-execution-trust-plc3-contract.md` 在使用前核实主体、作用域、权限与信任版本。Rust 当前用受信宿主持有的会话绑定、写者权限代次和一次待审请求关联授权，无可执行插件或持久信任。
- `plugin/plugin-lifecycle-plc6-contract.md` 要求产品编译、选择、发布、退役及实际消费各有明确责任。`key-designs/plugin-session-lifecycle-convergence.md` 分开会话成员与实际所有者。这里由 Coding 映射工具签名，Harness 的 Registry 仍独占注册。每次执行重新查工具身份与工作区读许可。
- `capability-dependency-and-mount-lifecycle.md` 的实例构造、失败逆序释放、共享引用、作用域等见 [S20](../system/upstream-scopes.md)。本模块只操作静态声明和同步读取，不等于完整图绑定或进程回收。

Rust `778bff359de674136fca6f6ebba7a0130f4138bb` 已含 PL02 `cc3070dd7`。对照 [PL02](../../design/plugins/02-assembly.md) 和 [Harness 治理](../../design/harness/02-governance.md)。原子注册负责核对计划和许可，却无法识别外部迟到的用户回答或替产品编译实际工具。现有公开路径有以下差距。

| 项目、责任方 | 证据和影响 | 判据 |
| --- | --- | --- |
| PL02-H.1，Coding 嵌入式只读扩展宿主，P03/P04.1/P06、J07/J13/J25、C | [Coding](../../../src/production/coding.rs) 的 plugins() 获取可变引用即改变产品版本。若走这个入口准备更新，预检或授权失败也会误伤已认可的请求。旧 operation 按名重新绑定，同名重装后只认名字可能串用。 | 本轮。限定原绑定、原写者代次与原待审计划。换代前按真实 Coding 签名检查整组，失败保旧。已准备的读取绑定旧路由，成功换代或撤权后不能穿透同名新工具。对真实临时项目执行被许可的读取，拒绝未授权文件。 |
| PL02-H.2，启动器、AppHost、会话控制与客户端，P03/P07/P08、J01/J07/J13/J25 | [launcher](../../../src/launcher.rs) 只处理一个文件和摘要，在正式 Binding 构造前单项启用 read。既有摘要不关联来源、写者、计划和有效期。 | 后续迁移。旧旗标不得直接代替交互授权。把已认证回答、真实会话绑定、写者转移、断连和超时接到同一生命周期。禁止从受控入口退回旧单项操作。四端及重启验证，涉及旗标承诺的变化另行确认。 |
| PL01-R2c 与 PL02-G，产品工具与实例，P04.2/P05/P06、J12/J25/J29/J34、B/C | [AI 校验](../../../src/ai/invoke/validate.rs) 允许至多 128 个工具，另验签名、模型和消息。Coding 已有三个内置工具。合法声明无法单独证明请求有效。 | 本轮只实测三内置加 125/126 个 read 别名的边界和离线请求准备。新工具行为、指令、角色与方法、另一种产品、真实模型消费、会话持续审批、写入与命令和外部资源回收仍待联调。 |

本轮独立入口保留现有 Coding、启动器和治理行为。现有普通启动流程尚未因此获得运行中更新能力。未承诺 Python 配置互读、隐式启用、UI、联网或工作区写操作。

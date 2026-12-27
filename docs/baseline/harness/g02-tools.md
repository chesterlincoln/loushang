# G02 · 会话工具的独立消费边界

[设计与复验](../../proposals/g02-tools.md) · [G02](../../work/05-release.md) · [R31–34](../../work/01-runtime.md) · [J07](../system/practice.md)

**问题。** 不装 Coding、AppHost 或客户端，受信宿主能否换一组工具并复用同一套检查与审批？关闭工具后，同名工具再出现，先前的计划能否被识别？本片查 P03.2 的依赖和权责，R31 仍需单独设计与实施。

## 上游依据

2026-12-27 UTC 核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f)，工作树 docs、src 未见差异。以下路径相对该提交。仅查设计和必要的公开协议。没有使用 Python 测试和示例。

- `docs/internals/strategy/strategy.md`、`glossary/loushang-product.md`、`architecture/{architecture-overview,subsystem}.md` 与 ARD-001 将模型与工具循环交给 Agent，Harness 负责治理，领域产品决定业务语义。后面三个路径也从 `docs/internals/` 起算。
- [共享边界的工具段](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/shared-capability-boundaries.md#L186-L205) 指定 Harness 协调允许、请求、实际启用、顺序与重绑定。产品提供默认集合、允许名单、新工具策略及执行上下文。插件贡献不产生授权。`architecture/harness/session-command-pack-boundary.md` 要求工具管理命令由中性端口支持，产品提供准入策略与展示内容。
- 为区分未配置和无限制，核对 `src/loushang/harness/capabilities/tools.py` 的 `ToolSelection`、`normalize_allowed_tool_names` 和 `ToolActivationSnapshot`。上界缺省拒绝，显式 ALL 才解除这道上界。可用、请求、实际启用、请求缺项和修订可分别表达。`session/facade.py` 的 `SessionToolsPort` 提供产品准入后的查询。`host/rpc/commands/model_settings.py` 的 `set_active_tools` 委派会话更改，之后另取状态。后三处源码都在 `src/loushang/harness/`。据此必须分清查询失败与更改失败。
- `architecture/coding/loushang-coding-rpc-mode-surface.md` 第 294 行没有把 active tools 列作权威会话状态。不能仅凭上述接口承诺重启保持选择、历史恢复授权或 Rust 兼容 Python 的 RPC、存储和旧版激活协调器。

## Rust 提交树

基准 `896d6fc30e7f6894257937132ee478bf2a7aa856`。只取提交树，不取并行修改及 HR25。在 [分层检查](../../design/02-layers.md) 的 governance 组合基础上再裁依赖。旧脚本共用输出的风险见 [QA02](../../reviews/system/build-isolation.md)。

| 位置 | 可复用的事实 | 本片不能据此签收的事项 |
| --- | --- | --- |
| [H02](../../design/harness/02-governance.md) 与 [Product、Interaction、call_key](../../../src/harness/governance.rs#L28-L93) | 受信产品交当轮工具表和方法、插件修订。调用键绑定协议 ID、工具名、参数、修订、描述和参数模式 | 键本身不含会话、选择历史和批准。缺少工具无法区别未注册、策略禁止、用户关闭。未配置的默认 verify 只适合无托管桥的受信宿主 |
| [运行桥](../../../src/harness/runtime.rs#L147-L176) 及其 validate、commit、execute | Run 把表交给模型上下文，校验冻结修订与表，使用 Agent 唯一循环 | 对照当前值无法发现中间撤下再恢复成原值。不能靠另一个客户端工具表补足 |
| [手工调用](../../../src/harness/governance.rs#L219-L242)、current_plan、record_decision、execute_approved 与 [会话转换](../../../src/harness/session/transition.rs) | 有序队首、批准前重检、新鲜写入和交付前写权、取消检查分别生效。批准记录是执行意图 | 批准通知之后不会再由 call_key 自动拦截所有业务变化。实际启动前仍靠受信执行端复核版本与权限。缺执行结果不得重放 |
| [Coding](../../../src/production/coding.rs#L155-L194) | 从活动插件提供签名，以方法和插件代次组成 revision，执行前重建计划 | 不能让 Harness 反向引入 Coding，插件代次不能替代独立会话选择的失效判断 |

[H02 历史记录](../../reviews/harness/02-governance.md) 的三方结论未覆盖新范围。[HA01](../../reviews/harness/authority-start.md) I1 有否决，D2 与 I2 旧五席限定原写者核验，隔离消费与有效访问失败已有证据。保留这些记录，不重复做目录故障实验，不据此沿用通过。G06 仍须对照完整原件和版本逐方复核。R31 依赖 G02，R32 接提案，R33 接授权与撤销，R34 接执行恢复。K05、K34、U15、U30 与四端 J07 仍须回验。

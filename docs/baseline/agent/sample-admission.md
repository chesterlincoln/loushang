# AG11 · 快照完成后还能否调用模型

[候选契约](../../proposals/agent-sample-admission.md) · [唯一循环](../../design/agent/01-loop.md) · [受管调用](../../proposals/guarded-turn.md)

## 依据

以 zhnt/loushang 的 lane/gui 提交 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 为准。以下路径相对 docs/internals，仅查设计，未查 Python 实现、测试或示例。

- strategy/strategy.md L95–106、glossary/loushang-product.md L32–56、architecture/architecture-overview.md L21–24、L71–83 把运行治理、产品与唯一循环分开。architecture/subsystem.md L146–174 给出应用宿主的绑定和有序释放责任。
- architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md L47–94 确认 Harness → Agent → AI，在固定循环中注入准备与模型调用能力。architecture/agent/README.md L37–44、L76–83 确认准备契约与工具后续顺序。所查设计未规定 Rust 的独立复核、错误优先级或计数位置，不据此推断 Python 已实现或缺失该检查。

## 可重现的缺口

Rust d0f6b3b74cb9e0293a3512c492f5bf059e02e19b，P02 与 P03、P07 的交界。以查询馆藏为例，受理时馆员有权使用原账号。准备第二次采样时已经取得查阅结果，尚在扫描已提交的工具历史，原账号资格失效，两个取消信号仍未触发。宿主应能阻止将这批内容交给模型 SDK，仍要对首次查阅和任何未结命令负责。

1. src/harness/runtime.rs L211–255 中 Driver::prepare 校验会话并可绑定记录器，随后复制上下文交出快照。绑定允许成功后零尝试。src/harness/governance.rs L42–50 的 Interaction 还没有 G3 的复核方法。不能把装配提案当成既有运行保障。
2. src/agent/mod.rs L94–132、src/agent/drive.rs L175–200、L243–277 的当前 Host 没有扫描历史之后的检查点。取消并不表达尚未观察的失权。循环开始计轮并发布 Sampling 后才走流式或完整调用。仅在 prepare 内查权会早于这段处理，仅在记录器、适配器复核会晚于 SDK 准入且记录器可缺省。
3. [AP07 G1–3](../../proposals/local-binding.md) 要求受信宿主保管原资格、串行复核并锁存失效。[AP08 T2 与 T3](../../proposals/guarded-turn.md) 分开规定 SDK、准备、记录、发送及后续使用。[接入待验项](../../reviews/apphost/guarded-turn.md) 明列 SDK 入口。新增检查贯彻该项要求，不扩展产品权限。

隔离原型先模拟准备时仍有权而交付前缺少复核的时序，在历史读取期间撤权，核查 SDK 入口次数。此复现不证明已发生真实网络发送。正式联调还须检查旧式宿主、原会话写权、服务代次、SDK 的每次尝试和终局资源。未承诺跨版本互通或持久授权。

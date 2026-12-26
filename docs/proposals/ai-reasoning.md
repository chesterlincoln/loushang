# AI13 · 选择可表达的推理方式

独立 SDK、提供商扩展和模型选择器都要知道一项控制是明确允许、明确拒绝还是未知。不能用缺省布尔值推断关闭能力。冻结声明变化时按新模型处理，继续遵守 AI06 的隔离规则。上游规则见推理控制基准。本节点核对原生 effort 和开关，未承诺相对等级别名、token 预算或任意额外厂商字段。

1. 保留 Capabilities.reasoning_required 和 reasoning_efforts 现有读取方式。新增只读方法 reasoning_requirement() 返回 Option<bool>，declared_efforts() 返回 Option<&[String]>。None 表示未声明，Some(false) 表示明确可选，空切片表示明确没有可调原生等级。显式 null 仍按非法声明处理。模型相等性保留这两个字段是否存在的信息，旧模型的适配器不会带凭证走到变化后的模型。
2. 对同一冻结模型，Model::resolve_reasoning(&Reasoning) 返回 Result<ResolvedReasoning, CallError>。ResolvedReasoning 包括 ProviderDefault、Disabled、Enabled { effort: Option<String> }。供自选 Adapter 和宿主解释配置。原始 Generation 在 Request 内保持不变。解析只证明目录语义可接受，具体传输仍可能拒绝，内置协议可用离线 prepare 进一步检查。
3. Default 有默认档时取该档，默认 none 解析为 Disabled，无默认档返回 ProviderDefault，不推断开启。Enabled 优先取明确的非 none 默认，否则仅在恰有一个非 none 候选时选择它。缺少活动档或多档无默认时只表达开启，不能凭列表顺序猜测强度。明确 Effort 只接受列表中的原生值。请求 Disabled 要求支持推理、没有强制开启且原生档包含 none 或显式 reasoningRequired=false。Effort("none") 还要求明列 none。不能满足一律 Unsupported，在任何扩展准备、认证、记录、发送与重试之前拒绝。没有推理能力的模型仅支持 Default。
4. 内置 Chat 支持原生等级时发 reasoning_effort。支持独立开关的明确格式以 thinking.type 表达显式开启或关闭。只有开关且未声明适用档时不得猜档。Responses 用 reasoning.effort。Messages 以 thinking.type 表示关闭或 adaptive 开启，显式等级同时给出 output_config.effort，未显式请求时保留 AI08 的 adaptive 条件。只要求开启且无可用等级时，协议必须能表达独立开关，否则拒绝。显式选择具体档位却无法编码时始终拒绝。
5. ModelId 不变而缺省控制改为明确声明时也需要重新核实目的地与授权。旧扩展不能再期待未声明的关闭请求到达 prepare。使用者应按实际原生控制补充声明，无法确认时选择 Default。此处无网络、状态写入或持久化。对任意未经验证的线路不保证服务端接受。将会话层相对强度、厂商映射与实际 HTTP 的联合验证列入 P01.2d 和 P01.3。

### 开关与协议的边界

即使目录能表达 Disabled，若 HTTP 只能用原生等级表达，必须明列 none。只有明确支持独立开关的 Chat 格式和 Messages 可用 thinking.type 直接表示 disabled。Responses 或普通 Chat 仅凭 reasoningRequired=false 不能合成一个 none。自定义传输可实现该提供商自己的关闭方式。未知能力时由使用者显式选择 Default，SDK 不静默降级。

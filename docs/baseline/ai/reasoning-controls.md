# AI13 · 可选的推理控制

参考 lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai/model-reasoning-effort-sources.md 第 36–59 行和 loushang-ai-public-api-design.md 的 CallOptions、ProviderRequest、Adapter Config。前者解释模型目录中的控制语义，不是 Rust 版本访问远端服务的实测结果。

| 用户决策 | 参考行为 | 66c923826 的落差 |
| --- | --- | --- |
| 未指定 | 采用模型声明默认值，缺省时留给提供商。相对等级与原生 effort 分离 | AI08 已复核目录默认值。自选 Adapter 还需自行合并 Generation 和 Model，调用方没有直接获取生效值的公开方法 |
| 启用 | 原生强度与启用开关分别映射 | 明确 Enabled 仍可选到默认 none。复现见[预览矩阵](request-validation.md)。Chat 的显式 enabled 有的只发开关，不能凭一个枚举断定所有协议表达相同 |
| 关闭 | 目录明确原生 none，或明确声明 reasoningRequired 为 false 且协议确实能关闭，才提供 Off。必需推理拒绝 Off | Capabilities 的 bool 默认 false，丢失缺项与显式 false 的区别。内置 Messages 目前能为未声明关闭的端点发 disabled。SDK 对不支持推理的模型和 HTTP 预览判断也不同 |
| 调整强度 | 原生列表缺省表示未知，空列表表示无可调强度。映射只应用一次，默认值是原生值 | Rust Vec 默认空会合并两种状态。内置数据没使用 reasoningEffortMap，外部绑定不能继承内置厂商身份。不能因没有映射数据就宣称已覆盖别名或预算式控制 |

后续须在原生三协议、内置厂商特例、外部模型和自选 Adapter 上核对。不可用单一厂商的请求选项约束全部模型。保留现有公开读取方式，避免泄露目录实现细节或协议私有内容。目录表示改变须回验 P01.1 的等值与覆盖、AI06 推理隔离、AI08 默认值及 AI09 的错误输入。会话层保存选择、切换后取舍、重启配置、四端显示和授权属于 P01.3、P03、P07、P08，仍须真实消费者闭合。

## 三协议反例

66c923826 独立 AI 工程中运行 cargo test --frozen --test controls。对三种协议分别传入合成绑定，在唯一主动档为 high、默认 none 时，Enabled 都没有生成 high。缺失 reasoningRequired 且仅声明 high 时，Disabled 在三种协议均成功生成了关闭请求。同名绑定在缺省与显式 false 间比较相等。第三个用例先在此断言失败，缺省与空列表的差异须另测。此次只使用合成目录和虚拟凭证，未访问外部提供商。归档 AI13/controls.rs 的 SHA-256 为 a2fe151a620e96022c85eb348f47700f25cf8b0a0c161940055c2ef09364d094，red.log 为 00778b08e7c508d459d5cf93acb8885ef39b365960e79f9bbe50120d9beab8be。

### 已有测试中的冲突

src/ai/catalog/load/default_tests.rs 的 adaptive_support_does_not_turn_on_reasoning_by_default 使用 data/route.json，补了 thinkingMode 和 high，没有明确声明 Off，却断言可以调用 Disabled。对照指定分支规则，这是缺失和 false 合并后的历史假设。保留其默认不启用、显式 high 和已声明允许时显式关闭的正向断言，另将原始缺省情形独立设为拒绝反例并复审。不能将旧测试的成功作为服务端接受的证据。

隔离原型新加的内置测试把上游说明中的厂商默认 high 当作本地目录显式默认。实际 data/models.json 的 deepseek-v4-pro 未声明默认档，只有独立开关和三个可选档。第一版原型错误地给 Enabled 选择了列表首位 low。这里两者都没有足够依据。复审版本保留只开启开关、不发送等级的旧行为，显式 Effort("high") 时仍必须发送 high。对只能用档位控制的协议，多档无默认时应要求用户明确指定。

### 全目录核验

AI13-D2 增加同名同址、声明存在性独自变化的回放与认证检查，以及逐个绑定读取原始目录、预览默认值、开关和全部原生等级的检查。首次使用共享构建目录时读到旧库，编译失败，记录作废并强制重建本地库。D1 原型复验 13 项有两项失败。合成 Chat 及内置 dashscope:openai-responses:qwen3.7-plus 均在允许关闭、未声明原生 none 时发出了这个等级。内置传输不能从可关闭推断特定编码。保留目录的可关闭结论，缺少独立开关格式且没有原生 none 时，HTTP 拒绝。此结论只涉及本地声明，不推断服务端实际支持或拒绝。

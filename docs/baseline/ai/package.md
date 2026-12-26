# AI26 · 从干净调用方复核整个 SDK

上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 第 70–111、118–154、189–258 行界定目录、只读请求、认证、能力和流。loushang-ai-adaptability-design-v1.md 第 38–70 行把账号、配额和工作区绑定交给宿主。用户要求每个逻辑包按能够独立开源使用的标准研发，当前无需另发 crate。

R2 历史起点 4c08a6332 已有 AI01–03。按旧评审的送审路径清单复核，以当前实现和全部新节点为准。旧原型和旧提案不在交付树中，其要求须由当前可运行的示例和黑盒用例重新证明。AI04 开始的目录修订及 AI05–25 已扩展来源、历史、请求和传输边界。详见[逐项对照](../../reviews/ai/README.md)。AI06 和 AI11 限定可见历史与推理的再使用，跨工作区和实际账号变更仍须宿主另行授权。

当前问题是独立验证要依赖评审归档中临时生成的工程。仓库脚本只在整个产品依赖树中验证 AI。若新代码误用上层类型、其他依赖启用的特性或应用入口，单用主工程的检查无法证明可独立消费。旧版公开示例分别验证一个入口，缺少从选择目录、冻结请求、处理流、回退到变更后重新选择的完整消费过程。应同时证明拒绝新目的地时不外发、不转移凭证和私有历史。上游和 Rust 都没有给 SDK 创设工作区授权的职责，应用层接入仍归 P03、P07、P08。

## 历史送审对象到 R2 的对应

按 [AI01](../../reviews/ai/01-catalog.md)、[AI02](../../reviews/ai/02-invocation.md)、[AI03](../../reviews/ai/03-transport.md) 保存的清单与 4c08a6332 的树双向核对。下列路径省略 src/ai、tests、examples 中已注明的前缀和 .rs。AI01–03 各次送审标识见[节点索引](../../reviews/ai/README.md)。旧送审中出现的临时日志不替代复验。

| 旧节点和材料 | R2 节点与证据位置 | 取舍和未闭合消费者 |
| --- | --- | --- |
| AI01 的 docs/proposals/ai-catalog.md、baseline/ai/README、design/ai/01-catalog，mod、catalog、catalog/audit、catalog/load、data/lab.json 和 models.json | AI01-R2、AI04、05、07、08、09。现增加 catalog/layers、load 下 auth_tests、default_tests 和 validation_tests、data/route.json | 提案由正式设计取代。身份按三元组，目录变更比较完整绑定。项目配置只能显式交给 SDK，P07 负责发现及切换 |
| AI01 的 catalog 测试和 select_model、extend_catalog 示例 | 上述节点和 AI26。新增 catalog_inputs、catalog_composition、identity_r2、endpoint_details、model_layers、model_defaults 测试。新增 authentication、endpoint_details、model_defaults、model_layers 示例 | 认证继承、重复声明、同名覆盖和离线回退，四端仍需展示歧义与来源 |
| AI02 的 docs/proposals/ai-invocation.md、design/ai/02-invocation、invoke/prototype、invoke/mod、invoke/validate | AI06、10–13、17、19–20。现增加 invoke/content、control、validate/limits、validate/pairs、response_json | 原型由调用引擎及独立测试替身取代。正文、附件、工具配对、推理、历史与严格结构化约束在发起及确认两端分开检查。用户许可由宿主决定 |
| AI02 的 invoke/runtime、assemble、invocation 和 lifecycle 测试、stream 示例 | AI14–20 及 AI26，另有 invoke/monitor。新增 controls、history_binding、excerpts、preflight、request_preflight、response_json、response_media、tool_events、usage、usage_queue、observe、deadlines、retry、response_receipt 测试 | 公开终态与用量、满队列、重试和私有历史。新增 reasoning、history_binding、resume_text、media_preview、tool_preview、tool_events、response_media、response_receipt、structured、usage、observe、deadlines、retry 示例。P02 验证未确认工具不可调度，P03 复验恢复 |
| AI03 的 docs/proposals/ai-transport.md、design/ai/03-transport、http、http/prepare、decode、sse、tests、routes 测试与 live、preview 示例 | AI07、10–25。现增加 http/decode/responses、http/tests 下 retry、usage、response_json、responses、chat_messages、outbound、frames、request_headers。新增 outbound 和 request_headers 测试及同名示例、stop_reason、interrupted_stream 示例 | 固定协议头和两个明确用途的附加头。上游静态注册表由内置协议分发和显式 Adapter 替代，未开放运行中替换全局注册。P07 核对真实凭证及许可，P09 实测真实服务 |
| 共同的 Cargo.toml、Cargo.lock、src/lib、scripts/check-ai.sh、.github/workflows/rust.yml | AI26 的 sdk 测试、sdk 示例与独立构建。CI 仍调用 scripts/check-workspace.sh，它运行全部测试与示例 | 独立库用临时根替换 src/lib，仅导出 ai。工作区和桌面 CI、发布及安装测试归 P09，不在本节点宣告通过 |

## 接口责任和恢复入口

- ModelId、Protocol、Catalog、CatalogError、Model、ModelSource、CatalogLayers、Modality、Capabilities、Defaults、Pricing、Authentication 的身份与取值规则由目录节点维护。名称、地址、区域、通道和厂商参数是已解析模型的只读事实。获取和撤销令牌不在 SDK 内完成。
- Context、Message、Content、Tool、ToolChoice、Reasoning、ResolvedReasoning、Pairing、CacheRetention 和 Generation 描述提交内容。CallOptions、Cancellation、Adapter、Request、Part、Output、HttpAdapter 明确一次调用与传输边界。信任第三方 Adapter 是宿主的独立决策，不能依靠 SDK 阻止第三方任意联网。
- complete、complete_structured、stream、ReplyStream、Reply、StructuredReply、ToolCall、Stop、CallError、Event、Usage、Cost 是实际消费入口。Trace、Stage、Recorder、Prepared、Outcome、CallMonitor、CallSnapshot、RetryPlan 负责记录、回执和只读观察。监视快照不产生授权，看到片段不代表工具已确认。
- 当前提案、现状与正式设计按 AI01-R2、AI04–25 逐项归属，见[公开文档](../../design/ai/README.md)和[评审索引](../../reviews/ai/README.md)。原始设计与新规则冲突的部分以后续同职责的正式设计为准。AI26 另行核对全部目标、历史摘要、实际运行和跨项衔接。与应用协作的义务不能由本表关闭。

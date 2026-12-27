# AI 包 · R2 逐项核对

[基准](../../baseline/ai/README.md) · [设计](../../design/ai/README.md) · [总台账](../README.md)

AI SDK 的[整包复核](26-package.md)两轮通过，应用接入和在线验证仍待联调。分项只按下表所列范围生效。源码路径相对 src/ai。Rust 的旧验收标识保留供追溯，不承担本轮通过证明。

| 节点 | 对象与验收反例 | 实际证据与下一步 |
| --- | --- | --- |
| P01.1a 稳定身份 | catalog.rs 的 ModelId 和 Catalog 查找、select_model、catalog 与 identity_r2 测试。缺失端点不得重选 | [两轮通过](r2-identity.md)，实现 9523250ba，授权边界待宿主验证 |
| P01.1b 显式分层 | catalog/layers.rs、ModelSource、with_json、HttpAdapter::prepare、model_layers 示例与测试、catalog_composition。旧适配器不得为新配置准备请求 | [两轮通过](04-layers.md)，实现 9523250ba，文件发现与刷新归 P07 |
| P01.1c 区域和通道 | catalog/load.rs、EndpointFacts、endpoint_details 示例与测试。信息缺失不得推断，声明相同不能消除候选歧义 | [两轮通过](05-endpoint.md)，实现 582b7c28e，客户端须验证呈现 |
| P01.1d 声明完整性 | data/models.json、data/lab.json、catalog/load.rs、catalog/audit.rs、extend_catalog、catalog。认证、传输、价格、能力、defaults 和覆盖规则逐项核对 | [基准](../../baseline/ai/declarations.md) · [认证声明](07-auth.md)、[默认值与上游名称](08-defaults.md)两轮通过。[目录校验](09-validation.md)两轮通过，已在 AI26 联合核对。[具名对象与刷新](catalog-shape.md)补验通过 |
| P01.2a 上下文与公开调用 | invoke/mod.rs、validate.rs、Context、Generation、CallOptions、Tool、Pairing。审查非法输入、工具配对、能力拒绝与输入大小 | [正文与媒体](10-preflight.md)、[回复来源及可见摘录](11-excerpts.md)、[工具预检与历史配对](12-tools.md)、[原生推理控制](13-reasoning.md)两轮通过。[调用头](25-request-headers.md)两轮通过。保留具名头策略，自定义传输不获内置凭证。已在 AI26 联合核对。[跨轮预算](roundtrip.md)两轮通过 |
| P01.2b 调用生命周期 | invoke/runtime.rs、Output、ReplyStream、Recorder、Trace、Outcome。覆盖提交前取消、重试、超时、背压和丢弃接收端 | [调用期限](14-deadlines.md)与[断线重试](15-retry.md)两轮通过。[只读观察与终态](16-observation.md)两轮通过，AI26 已联合核对 tests/invocation.rs、lifecycle.rs 与 stream 示例。[AI27 逻辑输入与正文](27-input.md) 两轮通过 |
| P01.2c 结果与费用 | invoke/assemble.rs、Part、Event、Usage、Cost、结构化与工具结果。不得把截断或缺价报为完整或免费 | [输出媒体](17-response-media.md)两轮通过，[工具事件](20-tool-events.md)两轮通过，已覆盖双模态交错顺序，AI21 联测逆序 ID 与身份后不重试。保留传输与终态联调义务。[用量与费用](18-usage.md)两轮通过，已补 AI16 互补用量一致性。AI21–22 已联测逐次 Chat 用量、Responses 不完整终帧与满队列取消。[JSON 唯一性与限额](19-response-json.md)两轮通过，P01.2d 复验 Responses 跨事件转义重名 |
| P01.2d 三协议 | http.rs、http 下 prepare、decode、sse 与 tests，tests/routes.rs，preview、live。逐协议分别核验完整、流式、工具、结构化、用量、错误和取消 | [Responses 接收](21-responses.md)两轮通过，已补 AI18–20 关联项。[Chat 和 Messages](22-chat-messages.md)两轮通过，已联测 AI18 用量和 AI21 参数及外层身份。[出站与认证](23-outbound.md)两轮通过，[SSE 分帧](24-sse.md)两轮通过，已补 Chat 严格模式及具名工具特性头。[账号辅助头](25-request-headers.md)两轮通过，已补 Responses 严格模式。新增 OAuth 之前需固定测试端点。实际线路仍待核对。无参数 live 不算实测 |
| P01.3 历史与授权 | SDK 历史推理、Harness 恢复、宿主切换。旧模型私有上下文不能自动送往新绑定 | [SDK 历史推理](06-history.md)与[授权后可见摘录表示](11-excerpts.md)两轮通过。应用权限仍待核验。P03.2、P07.1 和 P08.1–4 分别承担上层义务 |

[AI30 账号与传输矩阵](wire-matrix.md)完成 W1–4 两轮限定评审。[AI32 回环接收](loopback.md)另核接入等待及错误收尾。

## 旧节点与重审对应

- [AI01](01-catalog.md) 的 D、D2、I、I2a、I2b 拆给 P01.1a–d。D 和 I 的历史失败不因查找通过而消除，各自新证据见 P01.1a–d，AI26 已合并核对历史对象和跨项行为。
- [AI02](02-invocation.md) 的 D、D2、D3、D4、Ia、Ib、Ic、I2、Ib1–Ib5 映射到 P01.2a–c 及 P01.3。重点核对 Ib、Ib1、Ib2 和 Ib5 的旧失败材料。
- [AI03](03-transport.md) 的 D、D2、Ia、Ib、Ic、I2a–I2d、I3b、I3c、I3codec、I3d、I4codec 对应 P01.2d 及 P01.3。重点核对 D、Ia、Ic、I2c、I2d、I3b 的旧失败材料。

[旧对象与当前符号、正式验证和消费者](../../baseline/ai/package.md)已逐组核对。没有完成对应和新审查的项保持未通过。模块入口为 src/ai/mod.rs，辅助检查为 scripts/check-ai.sh，最终依赖隔离、独立示例与真实工作分别关联 SYS、P09 和用户任务 A/B/C。

# P01.1 · 端点区域与通道

同一 [lane/gui 版本](README.md) 的 `docs/internals/architecture/ai/loushang-ai-public-api-design.md` 在 Model Identity 中要求已绑定模型保留 region 和 lane。domain-model.md 第 38–45、87–92 行将二者归到 Endpoint，禁止用 preferred、默认项或候选顺序消除歧义。

2026-12-26 在 `0ab5bc1c26d9` 的公开目录和 Rust data/models.json 上分别计算 SHA-256，均为 `f5eebb35ebab4d8f3811124af0ca83cccbb7f5dea4efc26162b92160ef0d6247`。按 JSON 对象键唯一性独立读取，12 个提供商，14 个端点，44 个绑定。7 个端点声明 region，2 个声明 lane。两条 kimi-code 路线都是 cn、coding，其中一条 preferred 为真，简写依然必须返回歧义。

Rust 78cf31b6a 的目录保留完整 ID、协议和 URL，但 load::Endpoint 忽略这两个字段。选择者只能猜测，不能从 URL 或 ID 推导地理归属。第三方声明也可能不实，不能用作安全保证。P07 和 P08 的端点确认需展示实际目的地和来源，区分缺失的可选信息。目录还含 family、alias、lastUpdated、knowledge 等展示信息，指标含义与检索用途在 P07 模型发现时再对照，别名不代替三段身份。

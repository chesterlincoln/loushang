# HR05 · 工具已写入，下一轮请求却超限

[候选契约](../../proposals/limit-recovery.md) · [回填预检](../../design/ai/29-roundtrip.md) · [调用身份](../../design/harness/22-call-identity.md) · [评审索引](../../reviews/harness/limit-recovery.md)

## 需求和上游

P03.1 与 P01.2 的交界处有一个危险的误判。用户已允许一次写入，后续模型请求超限。用户重进会话要能看到原结果，既不能把整项工作标成已完成，也不能借重试多写一次。这里仅核 F12、AI-03 和 H-05 第三条的本地可恢复性。

核对 zhnt/loushang 的 lane/gui 提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。与 R2 基准相同，所引文件无本地差异。仅读公开设计。以下路径相对 docs/internals，证据区间随 D1 保存。

- strategy/strategy.md 第 11–17 行要求可治理、可追溯、可恢复。glossary/loushang-product.md 第 146–153 行把摘要、内容取舍和风险默认值交给 Product。architecture/architecture-overview.md 第 21–26、69–74 行、architecture/subsystem.md 第 223–265 行和 architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md 第 40–56 行明确了唯一模型与工具循环及依赖方向。
- architecture/harness/context-budget-accounting-boundary.md 第 7–27 行区分预算计算和产品缩减策略。architecture/harness/model-input-persistence-capacity-recovery.md 第 22–51、493–519、638–652 行要求区分未发候选与已准备事实，无法合法缩减时明确失败，恢复调用至多一次。自动恢复尚受条件约束。供应商报文容量核对与 Rust SDK 在准备前的严格结构预检分属不同环节。没有证据表明 Python 使用同一 JSON 项数上限或同一会话格式。

## Rust 起点和本轮缺口

在 `5b97f85e7805b1ba2792cd708d2740e53a1e0847`，AI29 示例本地合成配对，HR01 的 Large 例已用 Run、内存计数及真实会话，能查到一条结果。独立于运行对象的工具计数、跨进程取回原件及授权缩减后的严格核对仍要实测。现有 Assistant 记录完整调用键与可见文本，Result 记录键和结果。键能比对原件，无法还原调用 ID 和参数。旧日志没有可供普遍重建的完整请求，也不能从 Finish.reason 的显示文字认定超限阶段。

本次只验证一个受信宿主、一个独立本地任务的恢复判断。沿用 Session 的事实、Agent 的唯一循环和 AI 的严格检查。仅在隔离设计原型中新增预检投影。真实系统如何可靠保管原件、核对目的地和操作者、确认完整输入和未决意图、调度后续调用，须与 H-01、H-02、H-04、AG-03 及实际消费方另验。本轮不放行这些前置或 H-05 整项。

## 原件的输入边界

D1 的本地页码原件以三元组写出，第三项用普通 JSON 映射读入后才核对。实测在保留 65,532 个零的原数组前另插同名的非法数组，原件从 131,088 增至 131,096 字节。首个数组被末值覆盖，完整键仍与日志吻合。插入转义拼写的同名字段后为 131,101 字节，也被接受。两种情况的 Keep 返回 Limit，OmitDefinition 返回 FitsWithoutDefinition，说明在重新核对前已丢失输入证据。执行次数没有增加。

D2 将[基础 JSON 入口](../../design/foundation/01-json.md)放在本地原件读取的最前面，直接处理有界原始字节，再逐层核对结构和整数词法。两个原例均在读取时返回 DuplicateKey。恢复原件后原本有效的判断仍成立。此读取规则只适用于合成页码工具，不改变会话持久格式或 AI 入站协议。

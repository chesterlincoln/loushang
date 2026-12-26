# HR07 · 单会话增长的成本与事实边界

H-05 第四项 · [测量契约](../../proposals/session-growth.md) · [记录](../../reviews/harness/session-growth.md)

## 上游与需求

核对 `zhnt/loushang` 的 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，仅查 `docs/internals/` 设计。战略要求可恢复的工作状态，术语表 Session Identity Envelope 与 architecture 的 architecture-overview、subsystem 把机制和产品策略分开。受信宿主要在多轮查阅资料后继续同一任务，确认原调用、结果及位置，授权观察者只需看进度。历史越长，提交同样的新事实和重新进入会话要付多少代价？

- `architecture/harness/conversation-persistence-refactor.md` 以 journal 管物理追加，conversation 管仓库、分支和可重建索引，transcript 协调提交与回放。旧 file-store 边界的归属已被此决策替代。`session-inspection-boundary.md` 的观察值独立于持久格式与界面。
- `plans/2026-12-15-session-lifecycle-cost.md` 是提议，主要限制无关历史和插件开销，要求分开前台与维护、先定预算、按实际字节和分布核实。指定目标自身的增长要单测。上游候选数字不构成 Rust 的同会话承诺。未读取 Python 实现、测试、示例，未做两版格式兼容或性能对比。

## Rust 现状和反例

以 `359bd8f3ce3774e01ada93f24fa1d044e5f24da2` 为底。[H01](../../design/harness/01-session.md) 在受信目录逐次提交整份 JSON，单写者在确认前同步并校验。普通 8192 项、28 MiB 及含收尾 32 MiB 是容量界限，不能据此推出累计写量或进程峰值。[只读快照](../../design/harness/03-inspection.md) 与写者重开均回放，前者不恢复。只计内存 since 的成本会漏掉加载与 [活动投影](../../design/production/04-transcript.md)。投影、可见历史和新鲜批准是三种不同证据。

P03.1 / F12 若只看最终几百 KiB，逐次全量复制的累计代价可能被掩盖。缩短尾部、跳过写者核验或直接换回旧副本还可能使已确认事实消失。HR07 先用原 SDK 和真实文件测相同轨迹，保持观察与接管分离。H-05 其他项、AG-03、H-02、H-04、真实跨端和产品性能目标仍待分别复验。

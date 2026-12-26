# HOST05 · 已有文件的精准编辑基准

[黑盒提案](../../proposals/workspace-edit.md) · [评审记录](../../reviews/hosting/edit.md) · [用户任务 J27](../system/practice.md) · [重审覆盖](../../reviews/coverage.md)

## 需求与边界

[任务 A](../../acceptance/product.md) 中，回归所在文件已包含用户的暂存与未暂存改动。定位到一处表达式后，执行者应能只给出需要替换的部分，预览全部变化。拒绝后可以修订重提，批准到写入之间发生竞争则停止。B 同样需要受控地修改不同位置。[P06](../../PRODUCT.md) 明确要求精准编辑、新建、验证和撤销。本节点只验收在一个已授权、已存在的文本文件上，按同一份源文本指定多处变更，一份计划、一次审批、一次发布。审批由受信上层负责。本地原型包含模拟拒绝和独立批准的反向编辑，不签发业务撤销凭证。

核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，工作树干净。路径相对 docs/internals。历史[摘编](../../references/README.md)只用于对照职责，本轮以现行原文为准。只看文档与公开协议，未查上游实现、测试或示例，未实测 Python 行为。

| 现行依据 | 可确认的能力或设计 | 本节点的选择 |
| --- | --- | --- |
| strategy/strategy.md、glossary/loushang-product.md、architecture/architecture-overview.md、architecture/subsystem.md、architecture/coding/README.md | 产品选择工作方法和工具，通用执行与产品行为分层 | Hosting 提供独立本地能力，Coding 选择调用方式，Harness 治理，工作层依据真实回执判定 |
| architecture/harness/workspace-tool-pack-boundary.md、workspace-operation-boundary.md（同目录） | 工具包含 read、write、edit，操作层有独立的 EditOperations。路径、授权及产品策略不由无范围的本地适配器决定 | 保留使用者按片段表达修改的能力。在 Rust 收敛到已有计划与写入路径，不复制无范围入口 |
| architecture/harness/workspace-path-mutation-boundary.md | 规范路径可协调同一路径的变更，不决定调用许可。路径纠错由产品选择 | 复用 HOST02 的规范根复验和协作锁，不自动修正偏移，不回退到模糊匹配 |
| architecture/harness/tool-governance.md | 目标治理契约分阶段实施，选择和启用仍有边界 | 支持生成待审计划，保持现有显式准入和逐次批准。不能从上游设计推定两版审批互通 |

文档未确定跨语言通用的偏移单位、重复文本选择、重叠处理、版本与审批关系。下列契约是按 R2 与 Rust 当前公开输入推导的选择，不宣称与 Python 编辑请求兼容。

## Rust 已有能力和缺口

核对 rust/main@04121becd083b5c3c0a868d6e6d3536542af781d。

- [HOST04](../../design/hosting/05-discovery.md) 可在获准目录定位，Literal 提供 UTF-8 字节位置和再验证读取。候选没有写权，也不承诺跨入口文件未变。[W01](../../design/hosting/01-workspace.md) 按明确授权清单和固定命令打开。当前 [Workspace](../../../src/hosting/workspace.rs) 的 read 与 fingerprint 是两次独立采样。调用者自行拼接旧读结果，再对已变文件直接 plan(Write)，可能将后写误当成待覆盖内容。仅靠执行时核对计划版本不能消除这个前置窗口。
- [HOST02](../../design/hosting/03-identity.md) 已有按实例、全部输入、权限与结果绑定的 Plan、协作锁、同目录发布及未知结果处理。[HOST03](../../design/hosting/04-git.md) 能将同实例最新确认写入与工作树关联。精准编辑应直接利用这些事实，避免另设写入者、权限和回执。HOST01 的未收尾检查优先规则仍有效。
- [Coding](../../design/production/02-coding.md) 的 [工具实现](../../../src/production/coding.rs) 只给 read、全文 write、verify 和别名。[Harness](../../design/harness/02-governance.md) 绑定调用、审批与意图。产品仍需后续接入精准工具、源版本交付、权限轮换及独立核验，不能根据写入成功认定修复成功。
- P03.2/P06.1、J27 的余项包括缺席路径的新建授权、无覆盖发布、跨文件交付和有归属检查的撤销。新建不能把不存在当空文件，撤销不能把旧源码直接覆盖当前版本。这些需要独立的冲突与恢复判据，仍为必交。真实项目、外部模型、四端、重启和干净副本验收未在此节点闭合。

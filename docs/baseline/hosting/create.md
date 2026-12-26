# HOST06 · 缺席路径的明确新建

[黑盒提案](../../proposals/workspace-create.md) · [评审](../../reviews/hosting/create.md) · [J08、J27](../system/practice.md) · [重审覆盖](../../reviews/coverage.md)

## 用户工作和现行依据

[任务 B](../../acceptance/product.md) 的功能增加需要给既有项目补源文件或回归测试。[P03、P06](../../PRODUCT.md) 要求工作区保护用户已有改动、审批、验证和撤销。新文件可能恰好是另一会话刚写入的草稿，也可能是用户已经从工作树删除、尚未提交的旧文件。即使删除已暂存也应尊重。仅检查磁盘缺席或把缺席解释成空文本都会丢失这一差别。验收本节点时，应能展示精确内容，拒绝后另提，成功后独立核对，冲突时保留对方文件。留出核实和日后撤销依据，不能由同名、相同摘要或会话重开推定删除权。

复核 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。下列路径相对 docs/internals。历史[摘编](../../references/README.md)仅对照分层。只查设计与公开契约，未读上游实现、测试或示例，未验证 Python 运行行为。

| 当前依据 | 已确认与未确认 | Rust 取舍 |
| --- | --- | --- |
| strategy/strategy.md、glossary/loushang-product.md、architecture/architecture-overview.md、architecture/subsystem.md、architecture/coding/README.md | 通用运行与产品策略分工，Coding 选择工作方法与产品工具 | 本地发布与核实属于 Hosting。Harness 管理调用、准入和审批，Coding 选择目标、内容与后续验证 |
| architecture/harness/workspace-tool-pack-boundary.md、workspace-operation-boundary.md | 有 write 和底层写入、建目录机制。无范围适配器不决定安全、审批或允许根 | 不自动创建目录，不将产品的笼统写权限解释为新建授权 |
| 同目录 workspace-path-mutation-boundary.md | 支持路径规范化和同路径协调，产品决定输入语法与策略 | 明示现有目录和精确名称，禁止自动纠错。即使未使用协调队列的普通编辑器抢先占位也不能覆盖 |
| 同目录 tool-governance.md | 工具治理为分阶段目标契约 | 受信上层确认主体、当前范围、意图、内容和单次审批，不能凭上下文或之前一次写入授予新建权 |

公开依据没有确认 Git 删除冲突的处理、不可覆盖的发布点、目录同步失败的结局或跨语言回执格式。这些从实际任务推导，不声称两版协议兼容。

## Rust 既有契约与未闭合处

按 rust/main@d636270a179900479034e46e4d7e19aa8bf014d0 核实。

- [W01](../../design/hosting/01-workspace.md) 要求非空的既有输入清单。缺席名字不能作为普通可写文件准入。[精准编辑](../../design/hosting/06-edit.md) 也要求已有 Source。[发现](../../design/hosting/05-discovery.md) 查无结果不能证明缺席，更不授予写权。[HOST02](../../design/hosting/03-identity.md) 的写入最终可替换旧名字，不适用于新建。
- [HOST03](../../design/hosting/04-git.md) 只报告已有授权文件。缺席路径无法直接采集。新建须在独立获准 Git 元数据的前提下复用现有受限读取器，检查 HEAD、索引和路径前缀。Git 状态与文件系统不是原子快照。普通 Linux 本地、区分大小写的已有 Git 仓库先行，支持格式受现有读取器限制。未解释忽略规则，宿主需另核实目标适合交付。
- [Coding](../../../src/production/coding.rs) 只消费全文写入和检查。[治理](../../design/harness/02-governance.md) 仍需绑定新建操作、授权代次、实际调用和展示，处理拒绝、撤权及回执丢失。W01 读取故障误归 Denied 继续按 [HOST05 补证](../../reviews/hosting/edit.md) 单独追踪。
- P03.2、P06.1 和 J27 仍需产品接入、权限轮转、多文件交付、独立验证、带归属复核的撤销和重启核实。非 Git、其他 Git 格式、新目录和忽略策略的适用范围另核对。此节点不关闭任务 B 或四端产品验收。

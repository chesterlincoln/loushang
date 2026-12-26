# HOST04 · 工作区发现与检索基准

[提案](../../proposals/workspace-discovery.md) · [评审](../../reviews/hosting/discovery.md) · [实际工作差距 J27](../system/practice.md) · [逐包覆盖](../../reviews/coverage.md)

## 任务和依据

[任务 A](../../acceptance/product.md) 的用户只描述回归。在有暂存、未暂存及未跟踪文件的已有项目中，使用者需要找出定义和调用处、核对原文，再判断哪些文件要另行获准修改。B 同样需要跨文件查找，C 的只读工作不应虚构写入权或命令。[产品 P03/P06](../../PRODUCT.md) 和 J27 要求无需预列所有文件，授权、变更和撤销边界保持可核实。本节点只验收 Linux 本机项目从获准范围到按需读入的一段，包含未跟踪文件。目标是能为后续判断提供线索，不能仅据一次搜索证明根因、检查结果或交付。

核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，工作树干净。下表路径相对该提交的 docs/internals。历史[参考摘编](../../references/README.md)的产品与职责分层一致，以现行原文为准。仅使用文档和其中公开协议，未查 Python 实现、测试或示例，未实测其工具。

| 现行依据 | 已有设计或文档所述能力 | 本轮选择 |
| --- | --- | --- |
| strategy/strategy.md、glossary/loushang-product.md、architecture/architecture-overview.md、architecture/subsystem.md、architecture/coding/README.md | 多种 Product 共享执行机制。Coding 选择工作区、能力与策略，工具治理和模型循环分层 | Hosting 承担 Rust 本地机制。上层负责准入、会话、审批、输出选择和治理，执行层无 Product 依赖 |
| architecture/harness/workspace-tool-pack-boundary.md | 通用工具有 read、list、find、grep、修改及执行。含忽略、截断、取消、策略接合和可选 fd/rg；产品选择工具、根与风险规则 | 先直接提供列候选、路径片段、字面文本定位和取回正文。不执行项目程序、不下载工具。忽略语法、外发投影和工具装配另验 |
| architecture/harness/workspace-operation-boundary.md、workspace-path-mutation-boundary.md（同目录） | 本地操作及路径机制中立，调用者验证许可。路径变体和纠错可选，路径解析不授予权限 | 不照搬无范围后端。只接受显式根、目录和后缀，禁止模糊纠错。内容命中回读关联当时版本，禁止按任意字符串读文件 |

## Rust 现状与缺口

核对 rust/main@642a519bffc6b2a8e32bb1909d0964257778ead8。

- [W01](../../design/hosting/01-workspace.md) 和 [Workspace](../../../src/hosting/workspace.rs) 按 1–64 个指定输入和固定命令打开，单文件上限 256 KiB，总计 4 MiB。files 仅列已选输入，read 不能解决不知道路径的问题。[HOST02](../../design/hosting/03-identity.md) 已有规范位置和写入冲突保护，[HOST03](../../design/hosting/04-git.md) 核对授权子集的 Git 差异，均不提供通用发现。HOST01 管理验证进程，本节点不启动子进程。
- [工具治理](../../design/harness/02-governance.md) 和 [Coding](../../design/production/02-coding.md) 由受信适配器按调用交付结果，现有 [Coding](../../../src/production/coding.rs) 走指定文件、全文替换和固定检查。不能将目录发现等同于 W01 授权、会话持久许可或模型可见范围。
- 本节点的反例是超过 64 个候选时仍须能定位，越权名字和链接不能泄露到结果，候选被替换、目录被搬迁、换代或取消不能返回旧位置对应的新文本。单次预算耗尽不能伪装成未命中。
- P03.2/P06.1 后续须由 Harness 与 Coding 接入授权与撤销、可见工具及结果预算、扩大或缩小范围的交互、按需编辑与验证、Git 归属和安全撤销。P07/P08 还要接入普通入口并实测 A/B/C。大项目分区、忽略配置、多语言路径和长文本支持按真实项目继续验证；不得把这个受限接口当作整仓无遗漏或 J27 已闭合。

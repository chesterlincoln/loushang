# HOST07 · 授权文本读取失败的诊断基准

[黑盒提案](../../proposals/workspace-read-fault.md) · [评审记录](../../reviews/hosting/read-fault.md) · [HOST05 后补证](../../reviews/hosting/edit.md) · [J27](../system/practice.md) · [覆盖](../../reviews/coverage.md)

## 任务与上游边界

[任务 A、B](../../acceptance/product.md) 都需要读项目、提出修改、复核后写入和运行验证。[P03.2、P06.1](../../reviews/coverage.md) 要求能观察工作区失败，保护用户工作。获准的配置若在采样时遇到磁盘读取错误，宿主应先检查运行环境，避免建议用户扩大权限或改写文件。已经取到部分字节也不能当作一份有效的检查输入。

核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals) 的 docs/internals，相关文档工作树干净。仅查设计和协议，未读 Python 实现、Tests、Examples，未实测 Python 行为。历史摘编见[参考索引](../../references/README.md)。

- strategy/strategy.md、glossary/loushang-product.md、architecture/architecture-overview.md、architecture/subsystem.md 和 architecture/coding/README.md 区分通用执行、授权治理与 Coding 的产品判断。
- architecture/harness/workspace-operation-boundary.md 将读取、写入和编辑操作留在通用层，本地后端不决定产品审批。workspace-tool-pack-boundary.md 与 workspace-path-mutation-boundary.md（同目录）区分工具贡献、路径协调及产品策略。这些文件未规定 EIO 到 Rust 错误的映射。Rust 独立按 [W01](../../design/hosting/01-workspace.md)、[HOST02](../../design/hosting/03-identity.md) 和 [HOST05](../../design/hosting/06-edit.md) 的既有错误处置分工修正，未承诺与上游异常或协议互通。

## Rust 现状与缺口

基准 rust/main@ef7475782f4ee86031a3a52a1cea525f894fe54a。独立抽出该版 Hosting，重新编译 HOST05 补测探针。Linux x86_64 的临时项目中，先正常取源与提案，再分别对这两步中的配置正文 read 系统调用单次注入 EIO。两次均得 Denied，故障解除后同实例重新采样成功，原文、指纹未变。没有执行写入。该证据模拟系统调用失败，未制造真实硬件损坏。

- [Workspace](../../../src/hosting/workspace.rs) 已将打开时的 EIO 和元数据故障归为 Io。read_input 却把 read_to_string 的所有错误合并为 Denied，混淆了权限、非法 UTF-8 和系统故障。它服务单文件 read、打开时全量采样、指纹、普通提案、检查启动、写入锁内采样和发布前两次复核。[精准编辑](../../../src/hosting/workspace/edit.rs) 复用它取源和复核，[Git 观察](../../../src/hosting/workspace/git.rs) 的两轮工作树读取也复用它。[发现入口](../../../src/hosting/workspace/discovery.rs) 另有读取实现。并行 HOST06 新建尚不在基准提交内，汇合时须复核原输入采样、Git 错误转交和单次授权。
- [启动器](../../../src/launcher.rs) 传播 open 错误。[Coding](../../../src/production/coding.rs) 的 inspect 与重新提案将 read、plan 错误折叠成 denied，work 将指纹失败折为默认空值，execute 的一般错误带类名，Unknown 及确认写入后的指纹失败转未决。[插件读取](../../../src/production/coding/extensions.rs) 经 inspect 再将失败汇总为自己的 Denied。这里修正 Hosting 的分类，产品端仍须在 P06.1 接入时区分输入拒绝与环境故障并验证恢复提示。不得将写后独立读取失败推断为写入失败。

# R17 · 受管工作区无需指定检查程序

[任务与依赖](../../work/01-runtime.md) · [黑盒候选](../../proposals/r17-roots.md) · P03.2 / S05 / J18

## 用户与上游

用户只想阅读已授权的项目文件。两个项目同名，且宿主另有当前和保留的会话目录。不能为进入项目虚构一条命令，也不能因少了命令就脱离私有目录保护。

核对 [lane/gui](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals) 工作树 HEAD 为 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，所查文档与公开入口无本地差异。只读设计与导出，不推断运行覆盖。

- strategy/strategy.md、glossary/loushang-product.md、architecture/architecture-overview.md 与 architecture/subsystem.md 规定产品组合及宿主生命周期。architecture/harness/workspace-tool-pack-boundary.md 将工作区通用操作与产品选根、风险及默认策略分开。
- architecture/hosting/requirements.md 的 HOST-FR-001、002、005、006 要求确切启动输入、单个进程责任方、有界观察与能力不足时拒绝。src/loushang/hosting/__init__.py 导出进程和子会话契约。未见受管无命令构造或持久根登记协议。Rust 在 Hosting 复用本机目录约束，策略和登记仍由上层负责，不承诺 Python 格式互通。

## G06 · 适用条件核对

Rust `00a284021407a2e4a837b3dae8a380b382964dd4`。对照 R2 归档及下列索引，核对 D7、I4、D2、I1、D3 对应 request.txt 摘要和限定范围。未完成历史全量逐行、身份与时序复核，不登记旧制沿用。

| 历史节点 | 现有依据与处置 |
| --- | --- |
| [HOST09](../../reviews/hosting/private-state.md) D7 / I4 | 受信单进程已声明私有目录。roots.rs 的 workspace 要求 Command。I4 两次外评首试超时，保留旧记录。无命令组合需重新审查 |
| [HOST13](../../reviews/hosting/file-access.md) D2 / I1 | 独立 open_files 未关联任何私有根。workspace.rs 的 open_bound 已容纳两种选择，现有公开入口无法同时满足。不能以两项旧结论替代组合审查 |
| [HOST10](../../reviews/hosting/command-start.md) D3 / I2 / I3 | D3 原型 workspace.rs 摘要起始 ca1817161787，当前 c609e754ee52。I2、I3 索引的 11 件原件按 SHA-256 重验相符。I2 否决与超时保留，I3 仅隔离修复，D4 另行重审 |

受影响的文件与发现消费见 R18、R19、R33、R35–36、R39–40、K10、K34、U03。真实项目登记、跨进程重开、检查收尾与四端交接仍开放。

# 系统基准与取舍

依据 [zhnt/loushang 快照 lane/gui 0ab5bc1c26d9](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，以下路径相对该版本的 `docs/internals/`。只据产品文档和协议判断设计意图。相关设计状态不能证明 Rust 已实现或两版兼容。

| 上游材料 | 需要保留的语义 | Rust V1 的取舍 |
| --- | --- | --- |
| `strategy/strategy.md`、`glossary/loushang-product.md` | 复杂工作要能组织、运行、治理、验证和交付。产品决定领域语义，插件有条件地提供能力 | 用一次有修改、有验证、有交付证据的仓库任务检验完整链路 |
| `architecture/architecture-overview.md`、`architecture/subsystem.md`、`architecture/coding/README.md` | 上游 Coding 还负责部分终端装配。会话、执行事件、履约事实各有归属 | 拆开领域产品与四端装配，复用同一服务契约。保留独立的运行状态与工作结果 |
| `architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` | 已接受并落地的单循环，Harness 通过端口提供策略 | 采用单循环，借鉴 [Pi](https://github.com/earendil-works/pi/tree/main/packages/agent) 的工具边界和 [DSH](https://github.com/deepseek-ai/deepseek-harness/blob/master/docs/architecture.md) 的可撤销注册。避免插件替换执行状态机 |
| `architecture/decisions/accepted/` 下 ARD-004、005、019、022 | 恢复历史与当前授权分离。会话正文有独立归属。运行方负责进程回收。上游恢复及履约留存决策含部分实现 | 从新 Rust 会话开始验证读写、取消和不确定结果，先不迁移 Python 历史 |
| `architecture/apphost/README.md`、`architecture/appserver/README.md`、`architecture/appservice/README.md` | 装配、传输和托管会话协调分别负责 | 本地优先，共享操作语义，不要求本期复刻 Python 的所有托管拓扑与协议格式 |

## 相对本仓库摘编的变化

[摘编](../../references/README.md)固定于 a52b07cee197。对两版上述路径和决策目录做文档差异核对。本次依据用户指定的 lane/gui 核对术语表、系统职责、AI 目录和 GUI 会话约束。此前 main 分支参考过的 ARD-023 至 026 不在本次基准中，不作为 V1 依据。Rust 保留声明与授权分离、显式选择和失败清理，旧版迁移细节不作为新产品要求。完整插件 V3 提案仍需逐项判断。

[AI 能力清单](../ai/README.md)单列目录和协议。后续每个模块从相应的原始文档补充能力差距和验收，不从旧测试及示例反推。

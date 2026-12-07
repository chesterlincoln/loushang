# Python Loushang 产品定位调研

状态：调研记录，含本项目的待确认判断，不属于正式设计。日期：2026-12-07。
本文件可删除，正式设计不依赖本记录。

## 分析范围

参考项目：[Python 版 Loushang](https://github.com/zhnt/loushang)，固定提交 `23bc70179ad1e85826d468c92ac58b46a84d43e9`。
本轮仅分析产品说明、战略文档及术语表的相关章节，不据此认定所有设计已经实现。

| 来源 | 观察 |
| --- | --- |
| [项目说明](https://github.com/zhnt/loushang/blob/23bc70179ad1e85826d468c92ac58b46a84d43e9/README.md) | 当前聚焦编程工作入口与模型 SDK，其他领域入口属于演进方向。 |
| [战略文档](https://github.com/zhnt/loushang/blob/23bc70179ad1e85826d468c92ac58b46a84d43e9/docs/internals/strategy/strategy.md) | 强调复杂工作的持续运行、恢复、治理及成果验证，将工作方法作为可复用能力。 |
| [产品术语表](https://github.com/zhnt/loushang/blob/23bc70179ad1e85826d468c92ac58b46a84d43e9/docs/internals/glossary/loushang-product.md) | 区分通用机制与领域语义，并明确词汇和边界定义不代表全部机制已实现。 |

## 对本项目的启示（待确认）

- 产品价值聚焦持续推进工作、保留过程及核验成果，避免以扩展能力代替产品边界。
- 普通对话应直接可用；工作方法、多 Agent 协作及领域能力按需采用。
- 上游的领域案例可用于分析需求；Product、Harness、OEM 等概念是否需要，留待领域建模与架构设计论证。

## 本项目定位候选（待确认）

> Loushang 是可扩展的 AI 工作系统，帮助用户通过对话开展工作，按需组织 Agent 协作和工作方法，持续推进任务并核验成果。

主要目标用户与适用范围尚待讨论；产品形态在 S1.3 论证，能力优先级在 S1.5 确定。

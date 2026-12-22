# Python 版设计参考

本目录保存 [zhnt/loushang 主线快照](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b)，对应提交 `a52b07cee19785948dbadad3b21147cef5239f7b`。原文位于 [loushang-python/](loushang-python/)，Rust 版的分析与判断另存于[调研目录](../research/loushang-python/)。

## 阅读入口

| 关注点 | 上游原文 |
| --- | --- |
| 产品定位与术语 | [项目说明](loushang-python/README.zh-CN.md) · [产品战略](loushang-python/docs/internals/strategy/strategy.md) · [Product 与 OEM 术语表](loushang-python/docs/internals/glossary/loushang-product.md) |
| 系统结构 | [架构目录与阅读顺序](loushang-python/docs/internals/architecture/README.md) · [总体架构](loushang-python/docs/internals/architecture/architecture-overview.md) · [架构原则](loushang-python/docs/internals/architecture/loushang-architecture-principles.md) · [子系统职责](loushang-python/docs/internals/architecture/subsystem.md) |
| 设计决策 | [跨子系统决策](loushang-python/docs/internals/architecture/decisions/README.md) · [各子系统设计](loushang-python/docs/internals/architecture/) |
| 实现与设计的差异 | [当前依赖关系](loushang-python/docs/internals/architecture/generated/current-package-dependencies.md) · [Harness 职责归属](loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [差异清单](loushang-python/docs/internals/architecture/current-target-gap-ledger.md) |
| 目录外的设计说明 | [AI SDK](loushang-python/src/loushang/ai/README.md) · [HarnessGUI](loushang-python/gui/README.md) · [GUI 接口约定](loushang-python/gui/contracts/README.md) |
| 背景材料 | [草案](loushang-python/docs/internals/architecture/drafts/) · [历史设计](loushang-python/docs/internals/architecture/history/) · [迭代规格](loushang-python/docs/internals/specs/) · [实施计划](loushang-python/docs/internals/plans/) · [早期规格与计划](loushang-python/docs/superpowers/) |

核对设计时，先看文档标注的适用范围和决策状态。已接受的设计可能只实现了一部分。核对实际行为时，结合对应提交的[源码](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b/src)和[测试](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b/tests)。草案、历史记录和实验结果仅作背景参考。

## 快照范围

完整保留上游 `docs/` 的 1,002 个文件，包括 Markdown、JSON、PNG 和 SVG。另收录项目说明、AI、GUI、示例、实验和打包相关文档，以及 [LICENSE](loushang-python/LICENSE)、[NOTICE](loushang-python/NOTICE) 和 [第三方声明](loushang-python/THIRD_PARTY_NOTICES.md)。

原文及目录结构按上游保存。快照未收录实现代码、测试程序和构建脚本，原文中指向这些文件的相对链接需在对应的上游提交中打开。

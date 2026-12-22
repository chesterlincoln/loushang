# Python 版设计参考

本目录选编自 [zhnt/loushang](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b)，对应提交 `a52b07cee19785948dbadad3b21147cef5239f7b`。参考资料位于 [loushang-python/](loushang-python/)。Rust 版的设计结论见[正式设计](../design/README.md)。

## 阅读入口

| 关注点 | 阅读入口 |
| --- | --- |
| 产品定位与术语 | [项目说明](loushang-python/README.zh-CN.md) · [产品战略](loushang-python/docs/internals/strategy/strategy.md) · [Product 与 OEM 术语表](loushang-python/docs/internals/glossary/loushang-product.md) |
| 系统结构 | [架构目录与阅读顺序](loushang-python/docs/internals/architecture/README.md) · [总体架构](loushang-python/docs/internals/architecture/architecture-overview.md) · [架构原则](loushang-python/docs/internals/architecture/loushang-architecture-principles.md) · [子系统职责](loushang-python/docs/internals/architecture/subsystem.md) |
| 设计决策 | [跨子系统决策](loushang-python/docs/internals/architecture/decisions/README.md) · [各子系统设计](loushang-python/docs/internals/architecture/) |
| 实现与设计的差异 | [当前依赖关系](loushang-python/docs/internals/architecture/generated/current-package-dependencies.md) · [Harness 职责归属](loushang-python/docs/internals/architecture/harness/current-owner-map.md) · [差异清单](loushang-python/docs/internals/architecture/current-target-gap-ledger.md) |
| 目录外的设计说明 | [AI SDK](loushang-python/src/loushang/ai/README.md) · [HarnessGUI](loushang-python/gui/README.md) · [GUI 接口约定](loushang-python/gui/contracts/README.md) |
| 背景材料 | [草案](loushang-python/docs/internals/architecture/drafts/) · [迭代规格](loushang-python/docs/internals/specs/) · [实施计划](loushang-python/docs/internals/plans/) · [早期规格与计划](loushang-python/docs/superpowers/) |

核对设计时，先看文档标注的适用范围和决策状态。已接受的设计可能只实现了一部分。核对实际行为时，结合对应提交的[源码](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b/src)和[测试](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b/tests)。草案、历史记录和实验结果仅作背景参考。

## 适用范围

- [Coding](loushang-python/docs/internals/architecture/coding/README.md) 负责产品语义与装配。共享机制的实际归属见 [Harness 职责表](loushang-python/docs/internals/architecture/harness/current-owner-map.md)。
- [认证说明](loushang-python/docs/auth/oauth.md)明确由 `loushang.ai.auth` 管理 OAuth 凭据，应用层负责用户交互。
- [HarnessWork](loushang-python/docs/internals/architecture/harnesswork/README.md) 负责工作履约，`loushang.work` 保留兼容入口。
- [Plugin V2](loushang-python/docs/internals/architecture/harness/plugin/architecture.md) 的目标设计已接受。各项能力的交付范围见[插件目录](loushang-python/docs/internals/architecture/harness/plugin/README.md)。
- [原生终端核心](loushang-python/docs/internals/architecture/tui/native-terminal-core/README.md)是 TUI 的现行设计路线。

## 来源

本目录已移除上游明确替代或归档的材料。摘编、勘误和链接调整均在相应文件开头标注。历史引用可回到上游固定版本查阅。源码、测试和构建脚本未收录，相关相对链接请在上游打开。

[LICENSE](loushang-python/LICENSE) · [NOTICE](loushang-python/NOTICE) · [第三方声明](loushang-python/THIRD_PARTY_NOTICES.md)

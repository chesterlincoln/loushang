# Loushang — 设计文档

本分支 `rust/design-docs` 用于独立设计 Loushang，不存放实现代码。共同设计面向各语言实现，当前工程的实现设计面向 Rust。

## 文档组织

| 位置 | 内容 |
| --- | --- |
| `loushang-design-docs/` | 共同设计，可独立为文档仓库 |
| `docs/`，除 `research/` 外 | 当前 Rust 实现的技术、工程及实施设计 |
| `docs/research/<项目名>/` | 按项目组织的调研材料，可整体移除 |
| `AGENTS.md` | Agent 的工作规范 |

各实现工程维护自己的 `docs/`，引用共同设计并注明所遵循的版本或提交。共同设计保持自洽，不依赖实现文档或调研材料。

## 入口

- [共同设计](loushang-design-docs/README.md)
- [设计工作路线](loushang-design-docs/roadmap.md)
- [当前工程文档](docs/README.md)
- [工作规范](AGENTS.md)

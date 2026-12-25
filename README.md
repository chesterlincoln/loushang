# Loushang Rust

面向复杂工作的组织、运行、治理与交付。Rust V1 从软件研发场景开始，目标是让用户能审阅执行计划、控制工具权限、恢复中断的会话，并用实际差异和测试结果验收工作。

- [研发进度与验证入口](docs/STATUS.md)
- [V1 目标与验收清单](docs/V1.md)
- [Rust 设计](docs/design/README.md)
- [上游分析](docs/baseline/system/README.md) · [Python 版参考资料](docs/references/README.md)
- [开发工作规范](AGENTS.md)

## 来源与归属

本项目包含北京楼上星链软件开发有限责任公司开发的软件和文档。见 [LICENSE](LICENSE)、[NOTICE](NOTICE) 和[模型数据来源](data/README.md)。

## 早期研发

- [Coding 执行与交付契约](docs/design/01-system.md) · [内存原型及运行方式](prototypes/coding/README.md)
- [AI 目录契约](docs/design/ai/01-catalog.md) · [模型选择示例](examples/select_model.rs)
- [模型调用与网络验证](docs/design/ai/03-transport.md) · [Agent 循环](docs/design/agent/01-loop.md)

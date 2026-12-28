# 03 术语与概念定义

以用户在终端里用 Coding 修复测试为例，终端是交互方式，Coding 规定哪些测试通过后才能交付，Harness 负责管理执行。更换终端界面不应改变产品身份。

## 产品与装配

| 术语 | 定义 | 示例或边界 |
| --- | --- | --- |
| Platform，平台 | 发现、装配和承载产品的系统 | AppHost 承担平台宿主职责 |
| Product，产品 | 对特定领域提供完整语义、策略和体验的单元 | Coding 定义代码交付与验收 |
| OEM，发行配置 | 选择产品并覆盖允许调整的默认值、资源与品牌 | 可以指定默认产品 |
| Package，软件包 | 软件或资源的交付单位 | 安装软件包不授予执行权 |
| Capability，能力 | 运行时需要绑定的一项具名功能 | `harness.workspace` 可提供多种文件操作工具 |
| Plugin，插件 | 可单独准入和启用的贡献来源 | 同一插件可声明多项贡献 |
| Extension，扩展 | 通过规定接口接入的行为或声明 | 扩展受宿主生命周期约束 |

## 运行与记录

| 术语 | 在本文中的含义 |
| --- | --- |
| AI | 提供模型、提供商及其调用接口的架构范围 |
| Agent | 驱动模型与工具交替执行的运行单元 |
| Harness | 管理会话、资源、授权和执行过程的通用机制 |
| Workspace | 组织本次工作可用资源和操作范围的工作区 |
| Artifact | 可被工作记录引用和核验的交付物，如一份复验报告 |
| Session | 协调输入、回合与运行状态的会话 |
| Conversation | 供交互双方查阅和延续的对话及其标识 |
| Transcript | 按顺序留存的会话记录，可包含重建模型输入所需的信息 |
| Method | 规定一类工作如何开展、需要哪些证据的方法 |
| Work | 一项已受理、可跟踪执行结果的工作 |
| Goal | 可跨多项 Work 推进和判定的目标 |

涉及多种含义时使用完整名称。例如 AppHost 的 Product Session 表示同一时刻只绑定一个活动产品的会话，Harness Session 表示复用的会话执行机制。二者描述的是不同职责，不能据此推断需要存两份会话。

**设计依据**　[中文术语](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/glossary/loushang-product-zh.md) · [术语详解](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/glossary/loushang-product.md) · [Agent](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/agent/README.md) · [工作记录](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/README.md)

---

[← 使用场景与系统边界](02_system_context.md)　·　[目录](00_index.md)　·　[领域模型与生命周期 →](04_domain_model.md)

# 12 Coding 产品架构

Coding 负责将“修复测试失败”解释为仓库中的具体工作。它选择工具、组织代码上下文、确定验收范围，并向用户解释修改内容。模型调用、工具审批和会话调度沿用通用机制。

## 一项仓库任务的分工

| 用户意图 | Coding 决定什么 | 复用的机制 |
| --- | --- | --- |
| 解释函数 | 选取相关文件、符号与上下文 | Harness 会话、Agent 和 AI |
| 查找影响范围 | 选择语言服务或仓库架构分析能力 | 能力准入、工具调用和输出处理 |
| 修改并验证 | 定义允许的修改范围和验证方法 | Workspace 操作、审批与沙箱 |
| 给出可追踪的交付结论 | 解释测试结果是否满足本次要求 | Method、Work 和可选的 Goal |

LSP 提供代码符号等语言信息，Arch 用于确定性的仓库结构与依赖分析。两者独立挂载，Arch 可以在未启用 LSP 时工作。缺少语言服务时，普通对话仍可使用。如果用户要求找出某个函数的全部调用点，回答中应注明分析方式及覆盖的文件范围。

## 更换模型时

Coding 负责解释用户的选择和产品默认值。模型提供商、端点、协议与认证由 AI 管理。同名模型跨端点切换时必须传递完整标识。CLI、TUI 与 GUI 应调用相同的选择机制，展示层不另存一份具有决定权的模型目录。

## 恢复后继续修复

当仓库、工具或配置发生变化时，Coding 解释原会话的意图，并检查当前条件是否允许继续。读取上次的测试输出不会自动批准再次运行命令。日常问答无需创建 Work，只有选用持久化工作时才需要关联相应的 Work。

**设计依据**　[Coding](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/README.md) · [模型边界](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/ARD-003-provider-model-boundary.md) · [方法事实](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/method-facts-contract.md) · [系统环境](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/loushang-coding-system-context.md) · [托管工作](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/key-designs/hosted-method-work.md)

---

[← Product 与 OEM 装配](11_product_oem.md)　·　[目录](00_index.md)　·　[Method 工作方法 →](13_method.md)

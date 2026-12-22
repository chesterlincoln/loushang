# 工作区工具集

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/workspace-tool-pack-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/workspace-tool-pack-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.tools.workspace` 拥有可重复使用的具体工作区工具包。负责方包括读取，列表，查找，grep，写入，编辑和进程执行定义以及运行它们所需的支持代码。

这是规范公共负责方。产品导入直接而不是通过产品兼容外观层。

## Harness 的职责

Harness 负责：

- 与 Product 无关 `ToolContext`，上下文 provider/event - 沉积形状以及 `harness.tools.authoring` 中明确的绑定辅助函数；
- 工作区参数准备，取消，并更新辅助函数；
- 读取、列出、查找、复制、写入、编辑和敲击执行；
- 本地操作适配器，忽略匹配，差异代次，进程辅助函数，输出预览，切换投影和中性渲染器；
- 可选 `fd`/`rg` 发现，管理下下载机制和中性 `LOUSHANG_WORKSPACE_TOOLS_DIR` 位置覆盖；
- 策略强制执行管道和 `PolicyEnforcementError`，对注射的评估器和 Harness 审批解析器表示；
- `WorkspaceToolProfile` selection/decoration 加 `WorkspaceToolRegistry.register_profile()`，重用现有定义工厂，贡献解析器，包模型和注册表。

Harness 提供了通用的工作区描述。它没有导入 Coding 或 AI 软件包，选择一个产品工具包，选择允许的根目录，分类风险或解决凭据和模型。

## 产品职责

Coding 保留：

- 内置的包成员关系、默认激活和激活顺序；
- 产品调制工具描述和提示词片段；
- `PolicyEngine`，风险规则，审批默认值和交互式审批 UI；
- 工作区根目录/沙箱选择和产品解释；
- Coding 协议、命令、会话、UI 和会话记录投影。

`coding.control` 为这次合并被冻结。Model 注册表，提供商注册设置和坚持的模型选择不移动到 Harness 中。请求认证仍为 AI-owned，不迁入 Harness。

## Product 装配

`loushang.coding.tool_pack` 声明 `CODING_WORKSPACE_TOOL_PROFILE`，Coding 复制和 Product service/policy 输入。现有的 Harness 工厂和注册表创建和注册配置；Coding 不重复贡献解析或注册循环。这不是一个通用的工具外观接口。

共享的外部工具定位器接受遗留的 `LOUSHANG_CODING_BIN_DIR` 和 `LOUSHANG_CODING_AGENT_DIR` 环境别名，并重用现有的 `~/.loushang/coding/bin` 目录。新的安装默认到中性 `~/.loushang/tools/bin` 位置。

`loushang.coding.tools` 不是一个被接受的兼容性路径。通用调用方必须导入它们的具体 Harness 负责方，而 Pi 风格的别名则不会被结转。

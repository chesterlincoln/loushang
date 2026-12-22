# 工作区内的命令执行

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/workspace-execution-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/workspace-execution-boundary.md)（机器辅助翻译）

## 设计决策

Harness 拥有两个焦点工作区能力：

- `loushang.harness.workspace.truncation` 拥有确定性 line/byte 绑定的文本折射，UTF-8 后缀处理，中性折射元数据以及工具和 exec 预览已经使用的共享基准限值。
- `loushang.harness.workspace.exec` 拥有进程 request/result 记录，递增的输出记录，backend/update 回调协议以及本地的 `ExecService` 实现。

Coding 仍为产品适配器。它拥有命令风险分类，审批策略，会话 cwd 解析，扩展语义，工具结果投影，提示词措辞以及用户发布通知。

## 截断职责划分

移动到 Harness：

- `DEFAULT_MAX_LINES`
- `DEFAULT_MAX_BYTES`
- `TruncationKind`
- `TruncationResult`
- `truncate_head`
- `truncate_tail`
- 限制校验，line/byte 核算和 UTF-8-safe 后缀辅助函数

`loushang.harness.tools.workspace.truncate` 拥有工作区 grep 行限制，行短路，大小格式化，结构化细节投影。产品选择了用户阵容措辞，但不会重现导出这些机制。

`harness.presentation.collapse_text` 仍为渲染辅助函数。它增加了显示措辞，不取代字节绑定的抓取或交付物决策。

## 执行职责划分

移动到 Harness：

- `ExecRequest`
- `ExecOutputChunk`
- `ExecUpdateCallback`
- `ExecResult`
- `ExecBackend`
- `ExecService`
- 本地子进程，取消，流式输出，滚动捕获，预览和交付物机制

保持在 Coding 内：

- 命令内容和路径的策略评价
- 相对 cwd 解析相对 Coding 会话
- 扩展运行时绑定行为
- bash 工具结果转换和通知
- 显示 `loushang.coding.exec` 兼容性路径

请求捕捉场仍为调用方提供中性配置。其当前的默认值为兼容性保留；Harness 没有决定哪个命令产品可以运行。

`retain_output_artifacts` 默认值至 `True`，为现有的调用方保留诊断交付物契约。从未出版交付物路径的有限使用方可将其设定为 `False`；执行后端然后必须返回已绑定的预览元数据，而不保留捕获文件。交付物创建和清理仍然是后端负责的机制，而不是工具特有的 `unlink()` 逃生舱门。

`materialize_exec_request()` 在请求跨越异步策略或执行边界之前冻结继承的 cwd 和完整的合并环境。`ExecRequest.env` 仍然是对调用方可见的覆盖集；`effective_environment` 是执行专用快照，不得复制到审批，审计或会话记录投影中。`ExecService` 将实现的请求传递给定制的 `ExecBackend` 执行，这些执行必须尊重它的 `cwd` 和 `effective_environment`，而不重读宿主进程状态。单独进行策略评价的调用方必须实现一次，并在评价时使用相同的请求和执行。

物化故意保留了请求的命令和原生 `argv[0]`/shebang/wrapper 行为。它不冻结可执行文件查找，可执行文件字节或任意的文件由子进程读取。它是一种 cwd 和环境绑定契约，而不是沙箱或不可变文件系统保证。

## 公共负责方

由 Harness 负责的类保留其 Harness `__module__`，不从顶级的 `loushang.harness.__all__` 导出。Product 内部代码导入焦点 Harness 模块。`coding.tools.truncate` 随完整的 Coding 工具外观接口一起删除。

## 依赖方向

目标方向是：

```text
coding tools / sessions / extensions / policy
  -> loushang.harness.workspace.exec
  -> loushang.harness.workspace.truncation
```

Harness 工作区模块不能是导入 Coding，TUI，工作，方法或 AI。这一举动并不引入中性执行上下文，本身并不能满足证据关卡对该契约的中性。

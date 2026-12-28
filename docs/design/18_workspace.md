# 18 Workspace 与资源操作

Workspace 为文件读写、搜索和命令执行提供工作范围。目录路径是定位资源的一项输入。即使两个会话指向同一个目录，也应分别依据它们当前持有的权限检查操作。

## 以编辑文件为例

| 步骤 | 处理规则 |
| --- | --- |
| 解释输入 | 按调用方提供的工作目录解析相对路径，按需要展开用户主目录 |
| 定位目标 | 采用规范化后的路径。仅当原路径不存在时，才尝试产品允许的文件名变体 |
| 检查范围 | 根据解析后的实际目标重新检查允许访问的根目录和操作类型 |
| 执行变更 | 经工作区操作接口绑定的后端执行读、写或编辑，报告实际命中的对象与结果 |

例如，从桌面粘贴的截图文件名可能带有特殊空格。产品可以启用相应的名称变体，但替代路径也必须满足访问规则。路径解析本身不授予权限。需要串行化的修改按规范绝对路径排队，归一到同一规范路径的请求共用队列，不同路径可独立执行。

## 长时间运行的命令

命令的生命周期从受理延续到进程退出和资源回收。对话文本、停止指令和发往子进程的显式输入分别路由。即使从终端启动，子进程也不能默认接收用户在对话框中的输入。

用户切换窗口时，执行方仍负责收集结果。进度通知可以合并，界面可截短长输出，最终退出事实只能记录一次。用户只想停止某条命令时，控制请求必须带上目标执行标识。

## 升级时保留原有工作区

Python 基准中，已有旧插件设置、生命周期状态或软件包成员，但未发布新存储隔离标记的工作区沿用兼容路径。新标记发布后，即使新存储暂时打不开，也不能切回旧写入方。升级应保留设置、插件选择和会话历史，不要求用户清空目录。

**设计依据**　[工作区操作](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/workspace-operation-boundary.md) · [命令生命周期](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-022-command-execution-lifetime.md) · [升级兼容](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md) · [路径解析](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/workspace-path-mutation-boundary.md) · [命令执行](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/workspace-execution-boundary.md) · [平台能力](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/workspace-platform-capabilities-boundary.md)

---

[← 工具执行、审批与沙箱](17_tools_and_policy.md)　·　[目录](00_index.md)　·　[多 Agent 协作 →](19_multiagent.md)

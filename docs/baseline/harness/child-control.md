# HA07 · 子任务关闭时谁保管未释放的资源

[子树托管契约](../../proposals/child-control.md) · [注册与寻址](agent-registry.md) · [权限交接](child-scope.md)

本项对应 P03.2。核对 zhnt/loushang lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/harness/multiagent 下列设计。仅核实设计原文，不据此声称 Python 已通过验证，未查其实现、Tests 和 Examples。

- control-boundary.md 第 29–63、71–119 行。树级控制器编排准入、预留、上下文、载体、发布和首次投递。递归关闭计划先确认目标，再由深至浅逐项收尾。用户中断单轮和关闭子树是不同任务。
- run-handle-boundary.md 第 186–202、255–267 行。异步运行与父轮取消独立。关闭须中断并等自身工作退出，清理驱动后才释放名额。清理失败不得遗失原件，重试使用同一拥有者。等待者撤回不能取消实际清理。
- limits-and-projection-boundary.md 第 27–39、75–94 行。运行终态仍可收消息，只有实体关闭才释放名额。投影用于解释事实，不可据展示状态直接修改注册簿。

Rust HA06 只保护名字、树内身份和名额。仅凭一次查找无法阻止关闭后再次投递，丢失 Registration 也无法找回物理资源。因此这里先把占位和实际载体放在同一拥有者手里，落实一个本地控制器在多次调度间的行为。另需接入 Agent 循环、上下文构建、授权链、队列回执、事件与工作区清理证据。HA04 的父子撤权仍须独立验证，本文不能代替实际宿主接管、UI 消息路由或进程恢复。

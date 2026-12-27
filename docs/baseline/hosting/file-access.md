# HOST13 · 无命令的文件工作区

[工作区](../../design/hosting/01-workspace.md) · [发现](discovery.md) · [候选契约](../../proposals/file-access.md)

参考 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/harness。workspace-operation-boundary.md 第 1–24 行将读取、写入、编辑和定位分成可选操作。workspace-tool-pack-boundary.md 第 1–63 行把复用机制与产品选择、授权和投影区分开。没有证据要求只读或准备修改时必须先指定检查程序。

Rust 70b12e3cb 可从受信范围找出候选，并重新核实位置。Discovery 无需验证命令。进入普通 Workspace 读取、精确编辑或查看受限 Git 状态时却必须提供 Command。合法的校验程序及参数会进入工作区身份和检查计划。若宿主没有要执行的检查，填入占位程序会改变能力和身份，无法说明为什么需要它。使用者可自行封装，仍无法通过此入口明确表达缺少命令的事实。

本轮验证 W-05 与 C-06 中从发现到明确授予读取或编辑的用途。测试只用独立临时目录，保留模拟用户修改。检查、写入和创建仍须由受信宿主逐项治理。真实仓库、实际执行和 P06 交付保持开放。

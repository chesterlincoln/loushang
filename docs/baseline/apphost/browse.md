# U03-B · 先找文件，再决定读哪里

[登记现状](u03.md) · [启动契约](../../proposals/browse.md)

沿用 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。2026-12-28 北京时间复核 docs/internals/architecture 下两份原文，未用 Python 实现、测试或示例。

- gui-web-host-interface.md 78–85 将登记、打开、注销、会话数据和改变工作区区分。关闭浏览不应删除历史，也不能把选择动作当作再次启动其他工作。
- apphost/hosted-session-workflow-g17.md 180–196 将执行工作区、私有会话根与环境准入交给产品外层装配。展示端不能提供任意私有目录、解析索引或决定工作区的实际权限。

在 43cc3aec9 的 src/main.rs 中，除列模型和创建练习仓库外均转入 launcher::open。src/launcher.rs 要求预列文件、模型和检查命令，尚无法直接回答“谁计算订单总额”。K34、R35 支持由本机获准的 Coding 查找和回读。U03-A 限定了单协调者打开和再入的约束。将两者接到真实命令行，先验证普通仓库和私有目录边界。K36 对模型的读取、用户指令、持久登记、会话与四端切换另验。

# R17 · 重开时确认登记对应的目录

[任务](../../work/01-runtime.md) · [同进程绑定](r17-roots.md) · [重开契约](../../proposals/r17-reopen.md)

选中两个同名项目中的一个并退出。随后原目录被移走，新目录占用其位置。用户重新进入时，需要在取回会话、列文件或恢复批准之前得知原登记已失效。

## 依据

现行 [lane/gui](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 的 gui-web-host-interface.md 第 78–86 行由宿主接收绝对位置登记、列选、返回规范位置与范围。注销等会话所有者结清，保留历史。选择另一个项目不改变原工作的归属。apphost/README.md 第 95–104 行又将明确删除历史分开。只据设计，未实测 Python 行为。上游未在这些段落约定 Linux 跨进程目录身份字段。

Rust 在 1103c1abe 的 [roots.rs](../../../src/hosting/workspace/roots.rs) 中持有项目、活动私有目录和保留目录句柄。verify 只核对这一次打开的对象。重启后 open 会正常接受位置合法的新对象，不能说明它就是之前选择的项目。[工作区身份](../../design/hosting/03-identity.md)还含授权和命令，创建 Workspace 时已采样文件，不能用于恢复前的第一道核对。

## 实际缺口

[路径对照程序](../../../prototypes/r17-reopen/path_only.rs)分两次独立进程读取同一相对位置下的合成文件。第一次读到 first。旧根移走，重建同名目录后，第二次成功读到 replacement。没有会话恢复或外发。需要让下游在取得绑定前给出原先保存的依据。工程受信范围沿用 [HOST09](../../design/hosting/09-private-state.md) 的本地部署。登记清单归 AppHost，目录核验归 Hosting，不能让文件清单、项目名或工作区内部文件成为登记权威。

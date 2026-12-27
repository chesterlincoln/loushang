# 工作区与隔离

- [文件计划与命令隔离](01-workspace.md) · [评审](../../reviews/hosting/01-workspace.md) · [公开示例](../../../examples/workspace.rs) · [契约测试](../../../tests/workspace.rs)
- [HOST01 · 中断等待、定向停止和回收](02-lifetime.md) · [评审](../../reviews/hosting/lifetime.md) · [公开示例](../../../examples/check_wait.rs) · [契约测试](../../../tests/lifetime.rs) · [原生观测](../../../tests/hosting_process.rs)

- [工作区身份与并发写入](03-identity.md) · [评审](../../reviews/hosting/identity.md) · [示例](../../../examples/workspace_identity.rs) · [测试](../../../tests/workspace_identity.rs)

- [授权文件的 Git 基准与写入核对](04-git.md) · [评审](../../reviews/hosting/git.md) · [示例](../../../examples/git_snapshot.rs) · [测试](../../../tests/git_snapshot.rs)

- [按授权目录和后缀查找文件及读取行段](05-discovery.md) · [评审](../../reviews/hosting/discovery.md) · [示例](../../../examples/workspace_discovery.rs) · [测试](../../../tests/workspace_discovery.rs) · [R35 行段示例](../../../examples/locate.rs) · [行段测试](../../../tests/locate.rs)

- [已有文件多处精准编辑](06-edit.md) · [评审](../../reviews/hosting/edit.md) · [示例](../../../examples/workspace_edit.rs) · [测试](../../../tests/workspace_edit.rs)

- [保护空缺位置的新建](07-create.md) · [评审](../../reviews/hosting/create.md) · [示例](../../../examples/workspace_create.rs) · [测试](../../../tests/workspace_create.rs)

- [授权读取的错误分类](08-read-fault.md) · [评审](../../reviews/hosting/read-fault.md) · [示例](../../../examples/workspace_read_fault.rs) · [测试](../../../tests/workspace_read_fault.rs)

- [项目与私有状态的绑定和撤销](09-private-state.md) · [评审](../../reviews/hosting/private-state.md) · [示例](../../../examples/private_state.rs) · [目录契约](../../../tests/private_state.rs) · [释放契约](../../../tests/revoke.rs)

- [无需配置检查的文件工作区](13-file-access.md) · [评审](../../reviews/hosting/file-access.md) · [示例](../../../examples/workspace_files.rs) · [测试](../../../tests/workspace_files.rs)

- [登记后核对原目录](14-registration.md) · [两轮评审](../../reviews/system/launch.md) · [跨进程示例](../../../examples/reopen_project.rs) · [测试](../../../tests/registered_roots.rs)

- [已有文本的协作保存与末次核对](16-save.md) · [评审](../../reviews/system/launch.md) · [示例](../../../examples/save.rs) · [公开契约](../../../tests/save.rs)

- [只读项目对照件](17-copy.md) · [评审](../../reviews/system/launch.md) · [示例](../../../examples/review_copy.rs) · [测试](../../../tests/review_copy.rs)

# Rust 版正式设计

本目录收录已确认的 Rust 版设计。各项设计引用对应的 [Python 版参考文档](../references/README.md)，说明适用范围、关键约束和必要的设计取舍。

1. [Coding 的执行与交付契约](01-system.md) · [分层检查](02-layers.md) · [续接与核验](03-continuation.md) · [架构评审](../reviews/system/architecture.md)
2. [AI SDK](ai/README.md)
3. [Agent](agent/README.md)
4. [Harness](harness/README.md)
5. [领域产品与本地扩展](production/README.md)
6. [工作区与隔离](hosting/README.md)
7. [应用宿主与客户端](apphost/README.md)
8. [Foundation 的基础值](foundation/README.md)
9. [Method 的角色、产物与候选计划](method/README.md)
10. [HarnessWork 的受理、跨会话引用和重建](harnesswork/README.md)（work_ledger 以固定两个阶段配对两份来源，动态装配必须核对数量和对应关系）

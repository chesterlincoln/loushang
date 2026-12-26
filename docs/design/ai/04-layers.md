# P01 · AI 04 多来源目录

作为一个应用或独立 SDK 调用者，我需要解释模型来自哪里，允许项目精确替换一条路线，刷新出错时仍可使用旧的只读快照。沿用完整三元组、严格追加和显式凭证。替换通过单独 API 选择。拒绝在通用调用处搜索目录、切换端点或打开密钥文件。

## 公开契约

- CatalogLayers { user, project }.build() 接收两组借用的 Rust bindings JSON 文本，每组按调用方给出的顺序验证，返回 Result<Catalog, CatalogError>。空组合法，空文件、未知字段和同一组内重复 ID 非法。一个来源内同名端点的地址和协议须一致。低层即使会被覆盖也先验证。任何错误都不发布新快照，旧快照、正在运行的调用和原始配置保持原样。
- 内置、用户、项目按顺序生效。只按完整 ID 整项替换，不借用下层的路由、认证、头、协议提示、能力、上游 ID、价格或默认值。同端点的其他模型仍保留各自来源及绑定。get 和 resolve 的精确匹配、歧义和排序保持不变。撤掉一组并重建时，恢复下一层定义，不触发自动请求或重试。from_json 和 with_json 保持显式声明语义，后者不覆盖已有 ID 或借同名端点改道。
- Model::source() 返回 ModelSource 的 Builtin、Explicit、User 或 Project。所有外部来源都使用 Authentication::Explicit。只有内置模型具备内置认证。即使完整 ID 和 URL 相同，原 HttpAdapter 也不能给换了来源或生效配置的模型发请求。错配在 prepare 返回 Authentication。模型标识用于查找；不是授权或上下文迁移凭据。宿主须独立核实实际目的地，并在切换时丢弃旧授权和私有推理。
- 本节点不执行 I/O。装配方后续负责限制文件数量和大小、目录去重、安全刷新、跨会话绑定与授权，不能仅因模型在项目中存在就发送数据。

## R2 的可验证边界

- ModelId 的相等只比较三元组。Model 的 PartialEq 比较完整生效值，包含来源类别、显示名、能力、价格、认证方式、传输提示和默认值。相同内容独立重建可通过同一适配器的准备检查。任何字段不同均保守拒绝。相同类别和内容不证明项目身份相同，宿主不能跨工作区复用授权。检查仅约束 SDK 提供的 HttpAdapter，不能约束调用者自行实现的 Adapter。
- 严格追加在所有快照上都可用。先独立验证新增 JSON，按 ID 升序检查，重复完整 ID 返回 Duplicate。新增项若与既有项同 provider 和 endpoint，只有既有项全为 Explicit 且地址和协议一致才准追加，否则返回 EndpointConflict。已获准分层的同端点兄弟可共存，不能让它们妨碍无关端点的追加。原有显式追加规则不变。
- 范围限 P01.1 SDK。AI01 的禁止覆盖仍约束 with_json。AI02/03 的历史来源、传输发送和调用审核另行重审。外部装配者须校验文件来源和数量，刷新失败继续持有旧快照，无自动降级。P03.2/P07.1/P08 负责跨工作区许可与四端切换。不能拿离线示例证明上层已完成。
- 离线示例演示个人、项目、回退。追加和凭证错配两条测试先在旧原型失败，再在修订原型通过。使用合成凭证，仅调用 prepare，不发请求。

## 使用与实现

只需一个独立目录时调用 `Catalog::from_json`。只允许无冲突扩展时使用 `with_json`。需要按来源替换时，用以下公开入口组装候选目录。输入格式沿用 [AI01](01-catalog.md)。完整示例见 [model_layers](../../../examples/model_layers.rs)。

```rust
use loushang::ai::{Catalog, CatalogError, CatalogLayers};

fn candidate(user: &[&str], project: &[&str]) -> Result<Catalog, CatalogError> {
    CatalogLayers { user, project }.build()
}
```

在仓库根目录运行 `cargo run --example model_layers`。示例先选择用户模型，再加载同名项目模型。故意传入损坏的项目声明，保留上次有效项目绑定。最后显式撤掉项目来源，回到用户声明。保留快照用于查询，不意味着原授权仍有效。

按来源逐文件校验，在独立的有序表中按三元组替换。每层只在本层校验同端点的一致性，允许下层兄弟模型保留自己的端点。无外部来源时直接共享内置快照。对共 N 条声明，忽略字符串长度时构建耗时 O(N log N)，额外空间 O(N)。追加通过排序后的完整 ID 和端点前缀做二分查询。分层快照初始无 Explicit，追加也禁止与非 Explicit 共享端点，所以检查该前缀下第一个兄弟就足够。修改入口时须保持这一约束。

[需求依据](../../baseline/ai/README.md) · [评审记录](../../reviews/ai/04-layers.md)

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

## R02 · 解释覆盖和整批发布

[实测问题](../../baseline/ai/r02.md) · [外部契约](../../proposals/r02.md) · [完整示例](../../../examples/catalog_reload.rs) · [评审记录](../../reviews/system/launch.md)

运行 `cargo run --frozen -p loushang --example catalog_reload`。示例先使用项目声明。更新时项目层第二份文件含未知字段，错误指出项目层下标 1、第 2 行、字节列 11，仍使用上次成功的项目配置。显式移除项目层后回到用户声明，再移除用户层后回到内置声明。示例只打印固定输入中的地址，不读取凭证或联网。写入失败时退出非零，输出可能不完整。

### 独立 SDK

只关心生效目录时继续用 `CatalogLayers::build()`。需要解释覆盖时改用 `build_with_origins()`，成功得到 `LayeredCatalog`。用 `snapshot.catalog().resolve(selector)?` 找到生效模型，再把它的完整 ID 传给 `snapshot.origins(model.id())`。返回的切片先列生效声明，再列按优先级排列的后备来源。未知 ID 返回空。每个 ID 最多列三项。

`Declaration::Project(i)` 和 `User(i)` 在本次输入各自从 0 计数，`Builtin` 表示编入程序的目录。下标不是持久标识。即使当前 Model 相等，移除一份被覆盖的声明也会改变后备依据。每次刷新都须重建完整批次。移除最后一份声明时应提示该身份已消失，不可凭同名简写改选其他端点。

`LayerError.at` 指向被拒的来源，同层跨文件冲突指向后一份。`error` 保留原 CatalogError，供程序匹配。LayerError 的 Display 与 Debug 只显示来源，原错误可能含外部模型标识，不能直接记录。独立 SDK 不替调用者限读或决定是否切换。

### 宿主操作

```rust
use loushang::ai::{CatalogLayers, LayeredCatalog};
use loushang::apphost::catalog::{BatchLimits, ReloadError, reload};
use loushang::foundation::json::Limits;

fn refresh(active: &mut LayeredCatalog, user: &[&str], project: &[&str])
    -> Result<(), ReloadError>
{
    let limits = BatchLimits {
        documents: 16,
        bytes: 4 * 1024 * 1024,
        document: Limits::default(),
    };
    reload(active, &CatalogLayers { user, project }, limits)
}
```

宿主可用 `CatalogLayers::default().build_with_origins()?` 初始化当前快照。示例限额仅作演示。调用者先对来源去重、排序、限制实际读取量并排除截断。先核单份限额配置，空批也拒绝无效配置。再按用户层、项目层依次检查文档数、累计原始 UTF-8 字节、[单份预算](../foundation/02-catalog.md)。总量上限包含边界，0 合法，内置目录不计入。全部预检通过才进行业务解析，因此后文档超额可先于前文档的格式或内容错误报告。

| ReloadError | 操作 |
| --- | --- |
| InvalidLimits | 检查单份文档的字节、深度和值数配置 |
| Documents(at)、Bytes(at) | 核对首次超出总数量或总字节限制的来源 |
| Document { at, reason } | 对照本次来源及原文。单份超额和格式错误提供行和字节位置。绑定冲突与内容错误只给类别 |

[宿主](../../../src/apphost/catalog.rs)只读取公开的 `user`、`project` 切片，层内下标从零开始，两层共用剩余份数及字节数。严格追加和分层刷新共用单份计量与脱敏映射。

预检通过后，由 AI 独立完成解析、绑定和优先级裁决。[分层构建](../../../src/ai/catalog/layers.rs)的两个入口共用同一条绑定路径，每份外部原文只做一次强类型解码。用户和项目各持一份端点表，按提供商及端点核对同层事实。只有请求来源说明时才按完整身份保存声明位置，不缓存低层模型，不把下标加入模型相等规则。

刷新只在成功时用一次独占赋值替换目录和来源说明。失败可修正后整批重试。先前持有的只读目录或模型仍可读取，不因此延长授权。同步调用不负责磁盘事务、跨线程调度或重启恢复。U49 仍须把可信来源映射与对应快照同时切换，防止旧批次覆盖新批次。U12 负责外发前复核账号与地址。[契约测试](../../../tests/catalog_reload.rs)核对整项替换、同值不同后备、撤层、来源定位、混合错误优先级和旧快照保留。

[需求依据](../../baseline/ai/README.md) · [评审记录](../../reviews/ai/04-layers.md)

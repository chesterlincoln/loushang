# AI28 · 模型目录只接受具名对象

[基线](../../baseline/ai/catalog-shape.md) · [契约与迁移表](../../proposals/catalog-shape.md) · [刷新示例](../../../examples/catalog_refresh.rs) · [契约测试](../../../tests/catalog_shape.rs) · [评审记录](../../reviews/ai/catalog-shape.md)

## 加载、更正和回退

运行 `cargo run --frozen --example catalog_refresh`。示例用同一完整 ID 选择一个项目模型。刷新时遇到 `"defaults":[]`，报告原文的行和字节列，保留已选的项目绑定。将该字段改为 `"defaults":{}` 后可以重新构建。显式撤掉项目项才恢复用户项，再撤掉用户项才恢复内置项。原始文本只用于装载，诊断中不记录原文或凭证。

1. 从[合法声明](../../../data/lab.json)开始。根为对象，bindings 为非空数组，每一项及其 capabilities 都要有字段名。defaults 可省略，pricing 可省略或为 null。价格例如 `"pricing":{"currency":"USD","input":1,"output":2}`。input、output、reasoningEfforts 仍用列表。原文件若曾依赖位置数组，按[迁移表](../../proposals/catalog-shape.md#d2--输入与纠正)逐项确认后改为具名字段。有效的具名声明无需改动。
2. 独立加载使用 Catalog::from_json。禁止覆盖时用 current.with_json。允许同一完整 ID 跨层整项替换时才使用 CatalogLayers::build。成功后由宿主发布，失败时保留原目录。失败不会自动撤层、发请求或恢复某项授权。在途调用持有开始时的绑定。对已有工作区和账号，宿主还须核对实际目的地、配置和许可。
3. 解码失败按 InvalidData 报原输入内的行列，行从 1 开始，列为字节位置，可为 0。先重新格式化会改变位置。SDK 不提供文件名或层内序号。多份文件可按[诊断顺序](../../proposals/catalog-shape.md)由宿主用相同原文重建前缀，只标注首个失败来源，禁止发布诊断用的中间候选。内容矛盾、重复 ID 和端点冲突的类别沿用 [AI09](09-validation.md)。内置编译数据损坏会使本进程后续 builtin 和 build 保持失败，须修正数据并重建、重启。外部候选的错误不写入该缓存。

## 装载器内部

- **I1 · 读取对象。** [load.rs](../../../src/ai/catalog/load.rs) 的私有 Object 包装只用于目录中必须以对象表示的记录。Serde 的结构体派生也支持按字段顺序给出数组。这里在根及每个具名记录入口调用 deserialize_map，将 MapAccess 直接交给原派生逻辑。只读一次输入，不经过会覆盖重名键或丢失原位置的中间 JSON 对象。既保留字段缺省、别名及重复检查，也无需维护预检类型表。
- **I2 · 保留边界。** 外部只生成 Explicit 认证绑定。受信输入的 providers、endpoints、models、headers 和 adapter 仍由 unique 验证键，前三者的值也必须是具名对象。内置三级 auth 由 present 区分未提供和显式 null。允许缺省的 defaults 使用默认空对象，pricing 的 null 仍表示未声明。映射中的提示继续按协议检查，详情见 [AI09](09-validation.md)。公开值单独作为 Serde 目标时不授予任何目录权限。
- **I3 · 构建快照。** 字段读取后按现有模型约束检查。失败丢弃本次局部数据，不改变先前快照。不增加共享写入、后台任务、I/O 或重试。分层同端点异址的兄弟模型可共存，但不能与 Explicit 混用，同为 Explicit 时该端点的属性已验证一致。因此严格追加只需检查按身份排序后的首个同端点项，见 [AI04](04-layers.md)。若以后允许混用来源，须同步复查这一条件。

公开验证入口为 `cargo test --frozen --test catalog_shape`。内置合成反例通过 `cargo test --frozen --lib ai::catalog::load::object_tests` 检查，不开放可注入受信数据的公共 API。更换内部解码器时保留原有测试和使用示例，核对三层来源、错误定位及旧请求不改址。

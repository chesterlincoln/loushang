# G03 · 离线核对一个插件包

[来源与差距](../../baseline/harness/k01.md) · [D49 契约及错误表](../../proposals/k01.md) · [示例](../../../examples/plugin_verify.rs) · [契约测试](../../../tests/plugin_verify.rs)

书目插件的维护者收到第 2 版原件，要确认它与先前选定的包相符。运行以下命令，用标准输入传入 [D49 冻结原件](../../../data/resources/review.bundle)。示例将另行保存的预期编入程序，输出核对结果和条目数量。实际宿主须先获准读取包括正文在内的整包。

```sh
cargo run --frozen --example plugin_verify < data/resources/review.bundle
cargo test --frozen --test plugin_verify
```

## 独立消费

1. 在 Rust 2024 库根公开 foundation 和 harness::plugins，取 [Foundation](../../../src/foundation/mod.rs)、[插件](../../../src/harness/plugins.rs) 和各自的完整源码目录。沿用仓库锁及 serde 1 的 derive、serde_json 1、sha2 0.10、uuid 1 的 v4、rustix 1 的 fs。后两项供现有注册表和目录读取使用。Linux x86_64 下复验，未独立发包。下游工程只直接依赖这个本地 loushang 库。
2. 使用 `loushang::harness::plugins::author::{verify, Pin}`。先由宿主确认来源，限读到第 65,537 字节以识别超长输入，不能只读前 65,536 字节就宣布成功。读取失败、现场变动或来源不符时停止。入口只接受一份完整的内存原件，批量读取、总配额和取消由调用方管理。
3. `verify(bytes, None)` 只核对内部格式、声明关联与各文件摘要。复核先前选择时，从受信记录重建 Pin 的 id、release 以及完整原件的小写 SHA-256，调用 `verify(bytes, Some(&pin))`。若预期丢失，停止复核，重新取得可信记录或让使用者重新选择。不能从本次来件自行生成预期。摘要不证明来源。
4. 成功取得 Artifact 后，通过 manifest() 查看声明、pin() 查看身份、bytes() 取回含正文和原始空白的确切原件。每份 Artifact 自有数据，调用同步且无发布副作用，丢弃即释放。用户文字须安全展示，禁止将正文写入诊断。来源、产品准入、授权、激活和执行仍须分别核实。
5. 失败时按 Error.reason 和 Error.at 定位。下标从零起，严格字段解析错误保留行和字节列。基础格式错只定位到整份原件，见 [D2](../../proposals/k01.md)。若给冻结原件多加一个空格，初检仍可通过，示例复核应报 pin.sha256 Digest 并以非零退出。保留旧制品，取回原件再试。只有成功退出才可采用完整输出。

## 内部约束与交接

- [wire](../../../src/harness/plugins/author/wire.rs) 在原件上使用 [F01](../foundation/01-json.md) 核 65,536 字节、含根 5 层、1,024 值和重复键。先按固定字段检查对象及条目，不让位置数组被解成结构体，再对同一字节串严格解码，分别核格式 1 和引擎接口 1。旧工具和资源入口仍保持四层限制，不试读或回退。
- [check](../../../src/harness/plugins/author/check.rs) 先检查数量，再核包内引用、能力 ABI 1、依赖、精确操作请求集合和资源文件一一对应。能力和资源合计最多 32 项，依赖最多 16 项。小集合按原序直接核引用，用有序集合识别重复，在报错时保留下标。权限请求不证明宿主已发布该操作。正文与旧文本包和原生 Skill 共用字节及字符规则。长度先独立判断，以区分超限与内容错误。
- [verify](../../../src/harness/plugins/author.rs) 每份正文按解码后字节校验一次，整包按原字节计算一次摘要。核对身份、发布序号和预期摘要后才交出完整快照。调用不持有注册表、目录或执行器。第一版只支持声明和文本，不读取代码，没有动态装载 ABI。作者使用 [K01 制包](09-pack.md)。K03 持久安装、K04 依赖组装及后续真实调用须各自验证。

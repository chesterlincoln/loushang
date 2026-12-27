# K01 · 制作和交接一个离线插件包

[上游与缺口](../../baseline/harness/k01.md) · [完整字段、上限与错误](../../proposals/k01.md) · [制包示例](../../../examples/plugin_pack.rs) · [独立核对](08-verify.md)

书目插件作者将查询能力、宿主读取操作的引用、索引依赖、请求权限及引文提示交付为一份自含的 JSON 原件。维护者手中已有 review 第 2 版的预期，可在另一进程复读。两步都不安装、加载代码或授权。

## 第一次交付

在 Linux x86_64、依赖已缓存的仓库根运行。每次使用新的私有目录，制包标准输出是完整原件，标准错误列出静态检查结果和本次修订。须同时核实退出状态和完整输出，禁止用这份回执直接替换维护者的预期。

```sh
set -eu
out=$(mktemp -d)
cargo run --quiet --frozen --example plugin_pack > "$out/review.bundle" 2> "$out/review.pin"
cargo run --quiet --frozen --example plugin_verify < "$out/review.bundle"
```

成功时收件方报告原件相符、能力和资源各一项、未装载且未授权。输出介质写满时制包返回非零，即使原件已经写完也应丢弃本次结果，修正后另建目录重试。对照演练可在交付副本末尾加空格，原件仍可解析，独立核对报 pin.sha256 Digest。恢复已知原件后重试。真实交付须经独立可信渠道保管预期，读取方另核来源、访问范围和文件变动。

## 从自己的工程调用

采用[独立 SDK 依赖清单](08-verify.md)。下游只引入本地 loushang，使用 `loushang::harness::plugins::author`。

1. 构造 Manifest，使用普通包名和正整数发布序号。Capability 通过包内标识引用 Implementation，请求的 permissions 恰是这些宿主操作的去重集合。Requirement 声明需要的外部能力，不指向本包。能力和资源合计 1–32 项，依赖至多 16 项。资源包可只含文本，纯操作包可没有正文。
2. 为每项 Resource 提供一个同名文件，传给 `pack(manifest, &[("citation", "按页码列出原文出处。")])`。元组第一项是逻辑名，第二项是完整 UTF-8 正文。示例名称需与声明一致。调用方先获读取权、限制源数据并提供有序切片。每项正文至多 32,768 字节，整包连同转义和元数据至多 65,536 字节。
3. 从返回的 Artifact 取 bytes()、manifest() 和 pin()。失败按 Error.at 的字段或从零起算的下标修正，再构造新草稿。同步计算无共享写入，取消可在调用前停止，返回后丢弃结果。保持输入顺序及构建版本时重复制包字节一致。不同构建不保证紧凑编码相同，应核原件。

## 实现与复验

- [制包与核对](../../../src/harness/plugins/author.rs) 共用[声明和文件检查](../../../src/harness/plugins/author/check.rs)。内部迭代器同时支持借入作者切片和已解码文件表。出站尚无条目摘要，入站每项都带独立待核摘要。两条路径共用名称、数量、对应关系、权限请求和正文约束。
- [编解码](../../../src/harness/plugins/author/wire.rs) 共用格式和引擎版本。逐项检查后先限制正文复制总量，再按文件顺序生成一次正文摘要。向定长私有缓冲区紧凑编码，超额时丢弃前缀。完整生成后按实际字节计算整包摘要。入站独立重算，不以重新编码的结果代替原件。
- 执行 `cargo test --frozen --test plugin_pack --test plugin_verify`，再按需运行[独立脚本](../../../scripts/check-plugin-package.sh)。脚本需要已缓存的主锁依赖、Clippy 和 Python 3.11 以上。首行打印保留的临时工程位置。默认和任意精度两种宿主复跑[作者契约](../../../tests/plugin_pack.rs)和[收件契约](../../../tests/plugin_verify.rs)，逐字节比对[冻结原件](../../../data/resources/review.bundle)，另验写满与误引。构建目录仅供该次复验，取证后可清理。
- 仅支持本版静态声明和纯文本。K03 持久安装、K04 解析依赖、后续产品准入和真实调用各自再核。Pin 不证明来源，不传递权限。

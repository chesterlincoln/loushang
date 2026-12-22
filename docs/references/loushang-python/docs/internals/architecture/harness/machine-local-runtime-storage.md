# 本机运行时存储

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/machine-local-runtime-storage.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/machine-local-runtime-storage.md)（机器辅助翻译）

## 设计决策

Loushang 先按生命周期划分本机资源，再据此确定路径。路径由分类结果生成，不能用路径代替存储模型。

| 生命周期 | 规范根目录 | 示例 | 管理规则 |
| --- | --- | --- | --- |
| 持久化用户数据 | `$LOUSHANG_HOME/data` | 会话、用户索引 | 显式指定权威来源，兼容根目录只用于只读发现 |
| 持久化机器状态 | `$LOUSHANG_HOME/state` | 调试日志、跟踪记录、诊断输入 | 生成数据的服务负责规定追加写入和私有文件策略 |
| 可重建缓存 | `$LOUSHANG_HOME/cache` | 下载内容、衍生元数据 | 可以安全清除并重新生成 |
| 实时进程资源 | `$LOUSHANG_RUNTIME_DIR/runs/<run_id>` | 租约，草稿，交付物快照 | 每个应用程序运行一个 `RuntimeScope` 和一个独家 `RunLease` |
| 一次性刮伤 | `$LOUSHANG_TMPDIR` | 原子写入中间体 | 从未用作持久化引用 |

`LOUSHANG_HOME` 默认值对 `~/.loushang`。运行时根目录更喜欢 `LOUSHANG_RUNTIME_DIR`，然后 `XDG_RUNTIME_DIR/loushang`，然后在操作系统临时根目录下方使用用户特有的目录。路径解析是纯的，执行的不是文件系统 I/O。

## 装配规则

### 已接受的 lmux 受管配置布局例外

[lmux M0 契约函数](../apphost/lmux-contract-m0.md) 在 `$LOUSHANG_HOME/lmux/machines/<machine>` 下接受一个明确构成的 Linux 部署布局。它的注册表，application/control 状态，日志，缓存和可支配的实例抓痕仍然单独拥有，并以生命周期为界。AppHost 从信任的 Product 装配接收布局一次；叶使用方不解 home/environment 本身。明确的临时控制仍然获胜。凭据号实时转播机仍然在平台运行时命名空间号机下；规范会话和附着留在现有的决定权下，而不是 lmux。

这是一个可选的配置 Target，而不是变更到 `PlatformPaths` 默认值，普通的嵌入式 CLI/TUI 或现有的 Hosting 使用方。原生私有目录准入，稳定生命周期隔离标记，配额和共享 Session 写入方契约必须在激活前执行和核实。

### 共享装配规则

装配边缘一次解决 `PlatformPaths` 和 `RuntimeScope`，并注入不可变结果。叶存储使用方不重读进程环境变量，也不推断 cwd 或用户-home 策略。这使得测试中的一个作用域确定性，并阻止行为在中途通过一个运行改变。

`RuntimeScope` 只曝光运行本地命名空间。`RuntimeResourceOwner` 是应用程序级效果的负责方：它获得一个 `RunLease`，构造一个 ArtifactStore，为完整的运行保留两个功能，并以一个事务关闭。屏幕装配根保留了负责方，并在跑者退出后发布。叶输入路由器等服务只处置它们拥有的资源。

软件包边界跟随相同的职责归属拆分。基金会只供应机制级，产品级，不可知路径级和租约级原语：`loushang.foundation.platform_paths` 级和 `loushang.foundation.runtime_scope` 级。Harness 拥有交付物语义和 `loushang.harness.artifacts` 和 `loushang.harness.runtime.resources` 中的应用程序装配生命周期。基金会不得导入 Harness，并故意删除原 `loushang.foundation.artifact_store` 和 `loushang.foundation.runtime_resources` 模块。

```text
PlatformPaths (pure configuration)
        |
        v
RuntimeResourceOwner (application lifetime)
        |
        +--> RuntimeScope --> immutable run identity
        |
        +--> RunLease -----> liveness + stale sweep
        |
        `--> ArtifactStore -> immutable objects + portable manifest

RuntimeScope
        |
        `--> input-router lifetime --> DraftStore --> bounded clipboard drafts
```

具体存储不跨越装配边缘。生产者得到 `ArtifactWriter`；经核实的使用方收到 `ArtifactReader`；示意图导出商收到 `ArtifactSnapshotStore`。这些是单独的运行时代位，不只类型一个广义对象的视图。快照来源根目录在装配根生成投影时受约束；叶片不能每调用加宽。投影是可撤销的：关闭后先拒绝新的操作，等待已获准的操作完成，然后才释放租约。没有叶子接收租约，具体后端或决定权来删除运行树。

架构是事务性的。如果在获得租约后无法创建一个运行本地服务，则 `RuntimeResourceOwner.acquire` 关闭租约，在返回失败前删除不完整的运行。交互屏幕宿主和诊断信息 CLI 操作都使用相同的负责方而不是独立组装对等寿命。

## 崩溃恢复和安全性

启动扫瞄在其锁无法获取时，则视为有效的租约活动。活动运行从未被移除。不活动，有效租约的运行以原子方式被重新命名为 `.gc-*` 隔离条目，而租约仍然被锁定，然后被移除。中断的条目隔离被后期的扫荡回收。这阻止了另一个进程在 liverness 校验和删除之间获得一个解锁的候选项。没有有效租约的目录可能属于较老的运行版本，因此它永远不会自动被移除；这个保守的兼容性残留物可以在以后通过明确的维护操作处理。

扫瞄器只接受 32 - 特征十六进制运行 ids，拒绝不持有所有权的目录，不遵循符号链接，并在解锁前验证租约文件的 device/inode 标识。清理失败叶可回收残留物，不得取代应用的真关闭结果。

## 剪贴板图像作为草稿

剪贴板字节为瞬态提示词草稿资源，不是工作区文件，也不是会话会话记录。标准配置将其分级于 `<run>/drafts/clipboard` 以下，而标记则相对 `<run>/drafts` 而保留，因此用户可以看到 `@clipboard/...` 而不是机器专用的绝对路径。

`DraftStore` 同时拥有内存中字节和私有文件，直到提交，取消，EOF，例外的粘贴或路由器处置。它执行每个图像，附着计数和总草稿字节限制。超大小的图像在磁盘持久化之前被拒绝。它属于巢的输入 router/draft 生命周期，而不是 `RuntimeResourceOwner`；共享的 `RuntimeScope` 提供了它的位置，但没有为整个运行传输清理决定权。提交时，会刻意将字节转移至模型 - facing 边界和 path/cleanup 标识。

## Session 与可观测性分离

会话是持久化用户数据，因此从不位于 cwd-relative 运行时目录下。用户全球会话决定权为 `$LOUSHANG_HOME/data/sessions`；cwd 是一个 query/filter，而当前的 `.loushang/sessions` 路径只有兼容性发现。日志和痕迹是 `$LOUSHANG_HOME/state` 下的状态机器，而不是会话内容。诊断导出可以选择快照的可观测性文件，但不得静默包含会话记录。

## 运行交付物与显式导出

`ArtifactStore` 拥有 `<run>/artifacts` 以下的不可变对象，外加一个可移植清单，包含逻辑名称，类型，介质类型，披露策略，字节大小，摘要，时间戳和语义来源。物理机路径不写入清单，也不被公众 `ArtifactRef` 曝光；物理路径和文件标识仍为私有后端记录。存储在发布之前执行每个对象，计数和总字节边界。它需要一个已经存在的运行目录，并且从不创建，关闭或递归删除一个共享的 `RunLease` 树。

快照来源要求明确允许根目录。装配根在注入前将这些根目录绑在快照能力中。后端解决了来源，拒绝非常规或不持有所有权的文件并重新解析点，在有可用的情况下使用无后续打开，验证 path/file 标识，边框读取，并拒绝一个变更在捕获时的文件。存储从不推断来源路径的决定权，叶导出国不能供应或拓宽根目录。每个交付物宣布三个披露级别之一：

- `private`：绝不隐含分享；
- `redact`：只能通过强制性的修改导出者获得资格；
- `shareable`：调用方明确宣布内容安全发布。

首款生产使用方为诊断信息导出。CLI 装配根创造了短寿命的 `RuntimeScope`，`RunLease` 和 `ArtifactStore`；调试和追踪 `latest` 输入被复制到 `redact` 快照，只有稳定快照输入 ZIP。导出通过存储的标识和摘要检查来读取这些对象，而不是重新打开其物理路径。ZIP 是 fsynced 的，以原子方式发布，但没有取代现有的文件。默认机器管理的档案仍保留在 `$LOUSHANG_HOME/state/diagnostics` 之下，并以年龄，计数，总字节为界。明确用户输出路径没有收集垃圾。

调试和追踪生产方在 `$LOUSHANG_HOME/state` 下仍为旋转机状态；在瞬态运行下移动活性汇将失去坠机后所需的证据。会话同样仍然是持久化用户数据。ArtifactStore 因此统一了捕获，来源信息，配额，披露和导出，没有将不同的寿命折叠成一个目录。

## 持久化资源状态转换

Runtime 交付物，用户导出和 Session 数据块是故意不同的权限，而不是三个路径变为一个存储：

```text
RunArtifactRef
    +-- explicit export ------> UserExportRef
    `-- verified promotion ---> SessionBlobRef
```

`RunArtifactRef` 只有在它的 `RunLease` 是实时的时才有效，决不能被序列化成持久化会话记录。`UserExportRef` 是明确用户选择的目的地的回执；回执本身没有包含目的地路径，因为用户在发布之后拥有该文件。`SessionBlobRef` 是一个可移植，摘要含引用的字节完全由一个持久化会话拥有。所有三个都带有逻辑名称、类型、媒体类型、披露、大小和摘要；无人携带路径机。

提升通过来源 `ArtifactReader` 重读字节，校验大小和摘要，应用披露策略，写一个私有的同目录临时，fsyncs 它，发布时不覆盖。`private` 用户导出需要额外的选入，而 `redact` 导出则需要实际的编辑转换。Session 提升发布不可变对象和清单在其引用可能进入会话记录之前。

第一个持久化布局是故意会话本地而不是全球按内容寻址存储：

```text
$LOUSHANG_HOME/data/session-assets/<session-id>/
    manifest.json
    objects/<sha256>
```

对象为内容仅位于其拥有的会话内部。这样可以避免一个全局的引用计数数据库，并让删除，备份，恢复以及失败恢复本地的事务。恢复的会话记录报告丢失或腐败数据块，但仍可读。一个叉复制件只能从它所选的分支中到达引用，验证来源字节，并将其重写为新的会话标识。Transcript 删去提交；资产清理失败留下保守的残留物，而不是复活或部分删除会话记录。

可移植备份使用一个包含线化会话 JSONL 分支的单 `.loushang.zip` 绑定，严格可移植数据块清单，并验证对象。导入约束成员计数和字节，拒绝未申报，重复或转录成形的成员，在发布之前验证每个摘要，在会话记录之前创建目标数据块决定权，如果会话记录创建失败，则删除它。Plain JSONL 仍然是会话记录只交换格式，从不声明来携带外部字节。

持久化会话记录编码器接受兼容性读取的旧 `fullOutputPath` 字段，但再也不会发出。新的记录持续 `fullOutputBlob`；呈现使其名称合乎逻辑，而不是其物理位置。因此，持久化会话记录永远不能引用 `<runtime>/runs/<run-id>`。

## 持久化命令输出和图像

命令流和图像在不分享摄入适配器的情况下共享相同的 Session Blob 决定权。常见的不变量是，一个持久化事实包含一个带类型的，摘要含引用，并且从未包含一个物理的路径或者一个没有绑定的二进制文件载荷。

Session 装配边缘用 `$LOUSHANG_TMPDIR` 以下的私刮负责方将选定的 `ExecService` 包裹起来。它迫使全输出捕获到那个抓痕根目录，执行稳定的无尾读法，以原子方式将 stdout 和 stderr 作为单独的 `SessionBlobRef` 对象发布，并在返回前清除两个暂时的路径。这同样适用于成功，失败，超时以及取消的命令。失败仍为异常，但其无路径的工具结果细节带有保留的流引用，因此 Agent 工具结果和交互式命令记录都仍然可以回收。失败保留输出永远不要变更一个成功的进程结果或者遮掩原来的进程失败。

剪贴板，用户，screenshot/tool 结果和 assistant/generated 图像通过一个会话记录图像边界输入。在持久化消息提交之前，内置的 base64 被验证和定界，作为私有图像 Blob 发布，并替换为 Harness 专用 `SessionImagePart`。它故意不分级 AI `ImagePart`；只有成功的还原构造一个 AI 传输图像，所以提供商边缘有一个无水化的持久化占位符失败时拒绝操作。如果会话记录提交失败，则只将未改变的发布滚回。Model 上下文还原重读并验证 Blob；一个缺失或损坏的图像成为可移植文本标记，所以普通恢复仍然可以使用。

Model 输入快照是第二个耐久性的边界，不得重新内置水合图像。Product 会话记录边缘因此将精确已知的 base64 字符串和提供商数据 URLs 投射到按内容寻址 Session 标记在 Model 输入 v2 物化之前。Provider 适配器工程将图像位置编码一次进入稳定 `PreparedRequestBinaryField` 契约；Harness 在绕过任意 JSON 时从不猜测提供商传输键。标记只包含 Blob ID，编码形式以及一个非二进制文件的前缀。快照记录和投影版本号；重建需要自有的 Session Blob 读取器，验证对象，恢复提供商准确的原 JSON 形状，验证原逻辑和准备的请求哈希值。AI 类型和提供商适配器仍为存储-unaware。

Blob IDs 是内容摘要，因此 Model 输入标记幸存的分叉和绑定的导入没有引用重写。权威 `SessionImagePart` 仍然经过曲折并重写到目标 Session 标识上，这使得新的决定权中可以提供相同的摘要。Bundle 导出只包含可到达的 Blob 对象，并删除每个 - Session 决定权的完整对象。

## 统一机器资源控制面

`loushang.harness.machine_resources` 在这些不同的一生中暴露了一个可操作的视图，而没有假装他们共享一个删除策略。`loushang storage paths` 为纯路径投影；`storage status` 执行有界限的、只读的、不遵循的库存。既显示规范用户全球路径，又显示 cwd/user-home 兼容性会话根目录，因此 `cwd` 仍然是发现过滤器，而不是隐藏的存储决定权。JSON 输出的版本为 `schemaVersion: 1`。

`storage clean` 是预览，除非 `--apply` 是明确的。其初始变更接口有意缩小：

- 运行时运行仅通过 `RunLease` 活性证明而去除；
- 诊断信息清理只针对管理好的 `loushang-diag*.zip` 类别；
- Session Blob 权限只有在有效的规范会话删除墓碑正面授权开垦，完整限定的会话记录扫描找不到活声明时才会被移除。缺少，腐败，链接，无法读取或截断的决定权状态拒绝清理。

命令不递归删除会话，任意日志，缓存根目录或共享的临时根目录。这些资源或有更强的负责方或不能被证明仅从路径名中不活动。

`storage migrate` 同样是默认的预览。应用模式接受严格会话 JSONL 文件从 cwd，遗留的用户主目录，并明确提供兼容性会话根目录。应用重新验证由调用方提供的计划停留在这些根目录和规范目的地之内，解析精确的稳定读字节，并应用独立会话记录和聚合 Blob 预算。它验证每架 Blob，先复制 Blob 决定权，提交的规范会话记录次，并在提交被证明没有着陆时才将复制的决定权卷回。取消等待被屏蔽的提交结果；未知的回执在资产可收回之前与规范会话记录进行调节。来源保留。现有的目的地从未被覆盖过，而改变的来源会使其计划失效。这让迁移恢复拥有了绑定导入所使用的相同的复制第一事务，而不是将目录的移动作为标识变更处理。

Product - 显示发现，来源信息，冲突，连续性以及基于此控制面的选定资产健康投影，在 [会话发现与延续](session-discovery-continuity.md) 中指定。

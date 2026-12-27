# Coding · 从一个仓库和一个问题开始

[项目入口](../../../src/production/coding/project.rs) · [独立消费](../../../examples/open_task.rs) · [行为契约](../../../tests/coding_project.rs) · [依据与取舍](../../proposals/k34.md)

## I1　先接收任务

受信宿主先按[私有根约束](../hosting/09-private-state.md)完成登记，保管当前项目的 WorkspaceRoots。用户只提供仓库和需求。调用 `production::coding::project::Project::open(&roots, request)` 接收原文，返回的 Project 与原登记共用租约。打开时不会读取工作文件、发送消息或创建命令。当前入口供本地宿主调用。产品启动参数与 repair.v1 的行为保持不变。

## I2　决定本次能看什么

三个入口分别要求宿主先核准当前主体、任务、根与范围。示例中下列代码假设已导入 Project、Profile、Grant，且用户已明确批准各自的本地范围。

```rust
let task = Project::open(&roots, "解释汇总结果")?;
let guide = task.instructions()?;
let search = task.analysis("src", &["rs"])?;
let view = task.files(Profile::ReadOnly, &approved, vec![
    Grant { path: "src/total.rs".into(), writable: false },
])?;
```

- 只想了解项目时可以跳过指令。若获准读取根目录的 AGENTS.md，用 `source()`、`digest()`、`text()` 核对来源和原文。不可读时报告未载入，不猜测原因。内容按不可信数据处理，禁止自动授权、拼入提示或执行。
- 未知文件名时可单独批准[查找范围](../hosting/05-discovery.md)，包括匹配的未跟踪、被忽略及新增文件。用原 Discovery 和命中对象回读。发现遗漏时不能宣称已查全。
- 已知所需文件时，approved 是宿主针对本次任务提供的许可上限，选集交给 [Workspace](../hosting/13-file-access.md) 生成快照。上限不读取正文。ReadOnly 只接受只读选集。Development 也仅可为上限中明确可写的文件申请写入。文件工作区仅交给受信执行端。实际写入须另行审批。两个模式均不带检查命令。

## I3　错误与退出

任务按 UTF-8 字节计，最多 16 KiB。先查长度，再拒空白与 NUL。两个文件表各至多 64 项，每路径至多 512 字节，超限返回 Limit。空选、重复路径和越权返回 Denied。上限表先验边界和重复，选集随后验边界、权限及文件条件。更换许可时重建，不能退回旧实例。撤权先阻止新操作，取消并等待在途工作，丢弃旧结果，释放任务及派生对象后检查 `roots.try_release()`。按[登记](../hosting/14-registration.md)重开后重新授权和查找，旧命中对象不能复用。

固定示例用合成输入输出。宿主须对真实内容核密，显示前处理控制字符，向其他接收者披露前单独审批。调用前和交付前都须复核当前许可。不得把 Project 交给模型、插件或远程客户端。

在 Linux x86_64 的仓库根执行 `sh scripts/check-project.sh`。需要 Rust 2024、Clippy、Python 3.11 以上及已缓存的锁定依赖。临时下游仅依赖本地 SDK 与 tempfile，SDK 裁剪到本入口和 Hosting。脚本校核主锁子集、六项契约、示例输出、写满失败与越层误引。也可直接运行 `cargo run --frozen --example open_task`。

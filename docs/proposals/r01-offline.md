# R01 · 从公开目录判断同名模型该选哪条线路

[现状和上游依据](../baseline/ai/r01-offline.md) · [使用示例](../../prototypes/r01/offline.rs) · [契约测试](../../prototypes/r01/choices.rs)

## 设计候选 D2

1. **D1.1 只读列表。** 第三方程序调用 `loushang::ai::Catalog::builtin()?`，按 `models()` 的三段字典序查看全部绑定。输出完整 ID、显示名、协议、上下文窗口及流式、工具、结构化输出声明。显式显示不支持的能力，便于比较。声明不保证账号可用、请求能编码或服务在线。装载失败直接报告，不回退联网。
2. **D1.2 选择。** 用户输入交给 `resolve`，语法和大小写沿用[身份契约](../design/ai/01-catalog.md)。全名精确查询，冒号或斜杠简写仅唯一时成功。格式错误、无匹配和多解分别报告。多解按返回顺序列全名和能力，交用户用全名重试。失败退出 1，标准输出不写选择。无参数列举，超过一个参数拒绝。示例是 SDK 消费者，未定义机器输出协议。
3. **D1.3 恢复。** 仅保存完整 `ModelId`，恢复用 `get`，端点消失时停止。查询同步、可重复，无异步任务、凭证读取或授权效果。调用者持有快照，借用随查询结束释放，内置缓存可留到进程退出。无需刷新线程或取消协议。更换显式配置仍用相同查询，重绑或发送另行授权。
4. **D1.4 变更。** 使用现有内存快照作黑盒原型，避免再写一套匹配逻辑。以 [AI33 清单](../../scripts/readiness/tests/matrix.txt)逐项对照全名解析所得完整身份及协议，独立分组核对简写，避免用被测目录生成期望。升级目录须复核新增、移除及唯一变歧义的影响，重新冻结清单与数据。44 是这版的基数，不限制未来目录。

## 独立复验

Linux x86_64，需[SDK 构建环境](../design/ai/26-package.md)及 strace。在仓库根目录运行。仅取 AI 的十个直接依赖，禁用 Tokio 的 process 与 signal，不启用上层 feature。消费者只导入公开 AI。

```sh
set -eu
work=$(mktemp -d)
mkdir "$work/src" "$work/tests" "$work/examples" "$work/data" "$work/empty"
cp -R src/ai "$work/src/"
printf '#![forbid(unsafe_code)]\npub mod ai;\n' > "$work/src/lib.rs"
cp Cargo.lock "$work/"
cp data/models.json data/lab.json data/route.json "$work/data/"
cp prototypes/r01/offline.rs "$work/examples/"
cp prototypes/r01/choices.rs scripts/readiness/tests/matrix.txt tests/identity_r2.rs tests/catalog.rs "$work/tests/"
awk '/^\[dependencies\]/{d=1;print;next} /^\[/ && d{exit}
     !d || /^(serde|serde_json|url|async-trait|jsonschema|tokio|tokio-util|uuid|base64|reqwest) =/ {
       sub(/, "process"/,""); sub(/, "signal"/,""); print
     }' Cargo.toml > "$work/Cargo.toml"
cd "$work"
export CARGO_TARGET_DIR="$work/target" CARGO_BUILD_BUILD_DIR="$work/target"
cargo build --offline --example offline
cargo test --frozen --test choices --test identity_r2
cargo test --frozen --test catalog -- every_builtin_route_retains_source_metadata replacement_snapshot_cannot_silently_retarget_a_saved_selection
cd empty
query() {
    strace -f -qq -e trace=network -e inject=socket:error=ENETDOWN env -i ../target/debug/examples/offline "$@"
}
query
query deepseek/deepseek-v4-pro
query kimi-code/kimi-for-coding && exit 1 || test "$?" -eq 1
query kimi-code:kimi-code-anthropic:kimi-for-coding
```

## 当前观察

- 旧示例查询唯一简写只显示保存标识。新示例逐行对照 [models.json](../../data/models.json)，44 项共 132 行匹配。两条 kimi-for-coding 候选分别声明 Messages 不支持结构化输出、Chat 支持。简写退出 1 且 stdout 空，改用完整 Anthropic 标识退出 0。格式错误和退役端点分别失败。输出到 /dev/full 退出 1。
- rustc 1.100.1，独立锁的 179 项均在主锁 275 项内。身份 3 项、元数据及替换配置 2 项、新增清单 1 项通过。全名 44 个，两种简写各 28 个唯一、8 个歧义。误引 `loushang::production` 编译退出 101，E0432。新增示例和测试格式及严格 Clippy 通过。
- `unshare -Urn` 被环境拒绝。改用 strace 7.0 在空环境空目录对清单测试与示例拒绝 socket，所测查询零网络系统调用。未验证独立网络命名空间。Dryer、Crapper、Mutator 在 PATH 未找到，未推定质量指标。尚无产品四端或真实请求证据。设计待评审，未修改正式实现。
- 在独立测试副本中将矩阵第 25 项的查询改投第 30 项，模型名及协议相同，端点不同。仅核对协议时错误通过，改核返回的完整 ID 后，错配测试按预期失败，未改查询的 44 条均通过。仅变更消费者输入，未改 SDK。

# 自底向上验证

目标是验证核心模块能否脱离四端运行，以及 AI、Agent、Harness 能否脱离 Coding 使用。对 c23d75ef1 做了一次临时归档实验。未改动六层源文件和原有示例。去掉客户端、二进制入口、Web 静态文件及界面直接依赖，逐步向库入口增加公开模块。每一步都先编译并执行调用方，再添加下一层。

| 本次加入 | 运行示例 | 观察结果 |
| --- | --- | --- |
| ai | [stream](../../examples/stream.rs) | 离线适配器输出中文，终态 Complete，结构化结果为 zh |
| agent | [agent](../../examples/agent.rs) | 图书馆查询经两次采样、一次工具调用，09:00 开门 |
| harness | [governance](../../examples/governance.rs) | 只读用户拒绝清空便签，记录拒绝，原文保留 |
| hosting | [workspace](../../examples/workspace.rs) | 在隔离副本运行 cmp，先失败，替换一处后通过 |
| production | [coding](../../examples/coding.rs) | 基线 #7，变更 #11，复测 #15，Work 变为 Verified |
| apphost | [apphost](../../examples/apphost.rs) | 会话有写入者和观察者，拒绝后便签未改，#6 Complete |

六次进程均退出 0。上述实验验证源码和公开 API 的依赖方向，不能证明各层已独立发布、Cargo 依赖最小化或已覆盖 Python 的全部能力。上游范围见[分层核对](../STATUS.md#开发次序和实际边界)。日常工程仍使用原始 Cargo.toml 和锁文件。

## 复现

从仓库根目录运行。需要准备依赖缓存、Linux 用户命名空间和 bubblewrap。以下修改只发生在临时归档中。缩减后的清单会在临时目录离线更新依赖解析。

```sh
set -eu
d=$(mktemp -d)
git archive c23d75ef1 -- Cargo.toml Cargo.lock data examples src/ai src/agent src/harness src/hosting src/production src/apphost | tar xf - -C "$d"
cd "$d"
sed -i -E '/^(hyper|hyper-util|http-body-util|crossterm|unicode-width|clap|gtk|webkit2gtk) =/d; /^\[features\]/,$d' Cargo.toml
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
printf '#![forbid(unsafe_code)]\n' > src/lib.rs
for layer in ai agent harness hosting production apphost; do
    printf 'pub mod %s;\n' "$layer" >> src/lib.rs
    case "$layer" in
        ai) example=stream;;
        agent) example=agent;;
        harness) example=governance;;
        hosting) example=workspace;;
        production) example=coding;;
        apphost) example=apphost;;
    esac
    cargo run --offline --quiet --example "$example"
done
```

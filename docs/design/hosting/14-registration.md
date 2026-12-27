# 重开原项目

[现状与反例](../../baseline/hosting/r17-reopen.md) · [RR1–3](../../proposals/r17-reopen.md) · [绑定与释放](09-private-state.md)

## 从宿主登记到恢复

受信宿主只在首次选择目录时调用 `WorkspaceRoots::open` 或明确许可的 `initialize`。通过 `roots.registration_stamp()?` 取回核对串，连同规范位置、完整的私有目录清单、宿主项目 ID 和登记代次一起私下保存。不要在仓库内存放这份记录，也不要用它生成公开 ID。

重启时先锁定仍有效的登记，核对保护范围未变，再调用 `WorkspaceRoots::reopen(project, active, retained, &stamp)?`。传入同一组目录和未经修剪的原串。成功后按 HOST09 重新授权、核对租约与释放。多会话协调、旧代次失效和注销由宿主保证。注销只撤去登记，继续保护仍保存的历史。没有可信记录时停止恢复。

- 位置无效按 open 返回，不补建。核对串不匹配、版本未知或损坏时为 Conflict。保留旧登记，提示用户核实原位置，不能改调 open 继续会话。
- [实现](../../../src/hosting/workspace/roots/registration.rs)只从固定句柄取属性，按项目、活动、按规范路径排序的保留根依次计算 SHA-256。版本域之后每项依次包含长度前缀的路径原始字节、设备、inode、挂载和创建时间。输出 `roots-v1:` 加 64 个小写十六进制字符。调用方只原样存取，不自行构造。项目内文件改动不影响核对，丢失、替换、调整目录职责或保护集合须重新确认。
- 限同机、可信且稳定的 Linux 挂载。缺少挂载标识或创建时间时返回 Io。若文件系统会重复身份元组，或经历恢复备份、克隆、重挂等变化，须停止自动恢复。无法证明离线期间没有临时移动。核对串不提供防篡改、访问许可、跨机器或 Python 兼容保证。

## 运行示例

从仓库根使用两个进程和私有临时目录。示例只模拟受信宿主已有的两个位置，没有保留目录。实际宿主还须管理完整登记，不能用命令行传入的任意路径代替。

```sh
set -eu
home=$(mktemp -d)
mkdir -m 700 "$home/repo" "$home/state"
cargo run --frozen -q -p loushang --example reopen_project -- register "$home/repo" "$home/state" > "$home/record"
cargo run --frozen -q -p loushang --example reopen_project -- reopen "$home/repo" "$home/state" < "$home/record"
```

保留核对串再移走 repo 并建立同名新目录，重跑最后一行应失败。输出写入和刷新错误也会令示例失败，不得采信部分记录。

# G05 · 核对一次离线构建

[反例和旧证范围](../baseline/system/g05-build.md) · [黑盒契约](../proposals/g05-build.md) · [评审前置](../reviews/system/launch.md)

## 维护者怎样使用

从受信的仓库根执行。适用 Linux x86_64、系统 Python 3.14、rustup 默认目录的 stable 1.100.1 和系统链接器。目录查询需要本机默认 Cargo sparse 索引及主仓锁定的发行包，缺失时先在可信环境按主仓锁准备依赖。入口本身只做离线验证。

```sh
base=$(mktemp -d /tmp/g05.XXXXXXXX)
scripts/verify-build/verify-build "$base" catalog
```

BASE 必须是调用者持有、其他账号不可写的绝对物理目录，且祖先受信。分配前拒绝本级或祖先 Cargo 配置及 Cargo.toml，避免工作区自动纳入副本后改写上层锁，不覆盖已有目录。每次只用一个固定 CASE，不执行调用者提交的命令或工程。

| CASE | 消费者与业务判据 |
| --- | --- |
| catalog | [独立程序](../../scripts/verify-build/catalog.rs)只依赖本地目录 SDK。调用公开的 Catalog，取回 `kimi-code:kimi-code-anthropic:kimi-for-coding` 的完整标识。不取凭证、不发请求 |
| candidate、mutation | [同一消费者](../../prototypes/g05/main.rs)链接两个同名同版本的 policy，库源码时间戳相同。分别应得到 true 与 false。仅验证隔离判别力 |

[入口](../../scripts/verify-build/verify-build)先写 `BASE/<尝试号>/start.json`，再向标准错误打印尝试号，随后才启动工具。标准输出为一条 JSON。正常返回时可逐字核对同目录的 `result.json`。成功须退出 0、ok 为真、step 为 done、build 和 run 均为 0，并符合该项业务断言。核对 files 列出的 SHA-256、library、program、fresh 与 value。路径相对本次目录。fresh 只列 SDK 和程序，冷构建中任何产物意外命中均拒绝。不同目录的摘要不保证跨次相同。

- 退出 2 表示参数、建根或启动前置被拒。若未能建根，保留调用方捕获的 JSON，仅有编号不代表目录已建。
- 退出 1 表示验证失败或不能确认。按 step、error、工具和构建退出码定位。负值表示信号，null 表示未取得退出状态。编译器对入口源码的主错误只摘取错误号、文件名和行号。不要上传原始构建树、环境或工具输出。
- 中断后按已收到的编号核对现场。缺终态、未取得退出码、归档错误、记录冲突均保持未核实。不能把 start、留下的程序或单独的成功文件当作结论。无证据表明写者已退出时隔离现场。重试重新执行原命令，另给新号。调用方保管回执、输入版本与退出状态，核对归档并确认无写者后才释放自建目录，入口不删除证据。

## 实施决策

1. **I1 固定输入。** [构建模块](../../scripts/verify-build/project.py)按[输入清单](../../scripts/verify-build/inputs.sha256)复制和复核对应源码。真实工程只导出 AI 目录，依赖 serde、serde_json、url。只从受信本机复制所需索引项与校验过的发行包，私有 Cargo home 中解包。主仓锁包含可选依赖，先用 `cargo tree --offline --depth 0` 裁剪到本次工程，再核完整锁摘要。本次独立核对裁剪锁的 41 个注册表包均与主仓锁同名、同版本、同来源、同校验和。输入、Cargo 或锁变化须重新核实，禁止仅为通过而更新摘要。
2. **I2 核实实际产物。** 在新根内将 Cargo target 和中间目录显式指到同一处，禁用增量，白名单传递环境。用 `cargo build --frozen -j2 --message-format=json` 核对包身份、清单、目标、源、选项、冷编状态与实际路径。仅从新建的 run 目录直接执行已核实的程序。前后重算输入、库和程序摘要。避免仅根据程序退出或文件时间误判。
3. **I3 中断与上限。** [进程监管](../../scripts/verify-build/watch.py)按尝试串行执行。工具总期限 120 秒，每步标准输出和错误共 2 MiB。每约 250 毫秒及命令结束时核对目录内文件逻辑大小，超过 512 MiB 停止。收到 INT、TERM、HUP，或者超限时终止独立进程组。Linux 子进程收养机制让验证入口回收组内孤儿，组长与其余成员退出各等至多 5 秒。无法确认回收则保留失败状态。
4. **I4 适用限制。** 仅用于可信、无并发改写的本机输入、工具链与本地文件系统。磁盘抽查允许短时超量，阻塞文件系统调用不保证按时返回。未覆盖强杀入口、主机故障或主动脱离进程组的程序，不能作为运行不受信代码的沙箱。扩展到其他 SDK、平台、自定义缓存或插件前由工程维护者重核这些前提及异常清理。此范围不放行整包、真实模型或发行。

## 定向复验

在新的 BASE 执行。契约测试自动运行真实例子，日常无须再单跑同一输入。

```sh
python3 -B scripts/verify-build/test_verify.py "$base"
python3 -B scripts/verify-build/test_limits.py "$base"
```

- [外部验证](../../scripts/verify-build/test_verify.py)复用原型同一组对立副本断言，另查缺目录、祖先配置、上层 workspace 通配成员、取消后留证及重试。只在独立副本变更输入。误引上层预期在 main.rs 第 1 行报 E0432，不能把任意编译失败算作检出。另让消费者取反，构建和运行均成功仍须按实值拒绝。
- [限额验证](../../scripts/verify-build/test_limits.py)使用真实的父子进程、超量输出和稀疏文件。外部验证在 BASE 留下尝试目录与故障输入，限额测试结束后清理其独立临时目录。
- 本次先用旧原型重现缺目录时泄露路径、缺尝试号与未接目录 SDK，再接新入口。另在真实目录构建已产生 rlib 时发送 TERM，核对失败回执和原进程组不存在。原件交本轮评审归档。Ruff 0.15.8 的 McCabe 检查未见超过 8 的 Python 函数，Rust 消费程序经 rustfmt 检查。PATH 未找到 Dryer、Crapper、Mutator，未据此推定相似度、覆盖率、CRAP 或自动变异达标。

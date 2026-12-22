# G15 · 前台托管终端界面

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/foreground-hosted-tui-g15.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/apphost/foreground-hosted-tui-g15.md)（机器辅助翻译）

## 结果与范围

一个用户明确选择一个前台托管 TUI，创建或选择一个命名的 mux，在独立 Session 窗口中工作，退出，之后恢复规范历史。控制器进程拥有其子项应用程序。退出客户端结束该前台应用程序；逻辑的 mux 解析并不是进程还活着的保证。G16 需要单独的可拆卸的部署契约。

此目标接受 G15 设计，然后执行 G16. 它并不仅仅因为 G16 再利用了这个设计的一部分而给整个 G15 UI/launcher 执行的标签。每个再利用的职责必须拥有自己的 implementation/evidence 条目。

不在范围内的事项：daemon/service 安装，背景发现，网络监听器，自动 restart/replay，实时运行时从嵌入式 TUI，多个写入方转至一个 mux，默认激活，新的顶级软件包以及功能与每个 Coding 嵌入式命令或附着类型均匀。

## 需求

| ID | 可观察的验收条件 |
| --- | --- |
| `G15-EXPLICIT` | 安装明确的选择启动一个子项；省略值为嵌入式启动和导入不变 |
| `G15-ADMISSION` | 无 Shell，传输提供可执行文件，环境路径重新发现，未接收环境或工厂横跨发出边界 |
| `G15-LIFETIME` | 启动 cancel/failure 和多次关闭保留一个 process/connection 清理负责方；超时从未报告过干净的应用程序关闭 |
| `G15-INTERACTION` | 输入，流化回复，审批，中断，本地窗口选择和独立草稿通过 AppClient 工作 |
| `G15-MUX` | 命名为 mux 选择，命令的成员和注意标记可见，不创建进程每 mux 或窗口 |
| `G15-RECOVERY` | cwd/home 选择是明确的；重新启动恢复稳定的 mux/member/Session 标识和新的附着，不积极工作 |
| `G15-CAPABILITIES` | 不可用的功能在效果发生前明显被拒绝，而不是丢弃或转换为客户端文件路径 |
| `G15-EVIDENCE` | 假终端回放和已安装的原生 Linux/macOS/Windows 方案可以证明完整的用户路径 |

## 逻辑环境与物理环境

逻辑角色是用户，信任的 Product/OEM 装配，托管应用程序以及现有的 Session 决定权。UI 通过 AppClient 翻译用户意向；它没有获得 Session 或进程能力。Product 接受配置和可执行文件材料。Hosting 只接收被接纳的进程请求和准备能力，而不是一个天体关系图。

物理装配(对角表示 constructs/binds，而不是导入)：

```text
client Product command
  constructs optional AppHost launcher
    binds Hosting process lease to AppServer byte port/client
  constructs Harnesstui hosted shell with borrowed AppClient
    renders through generic TUI

complete child executable
  constructs G14 Coding composition and G13 application
    binds AppServer connection to AppService semantic port
      resolves canonical Product Sessions
```

没有 Python 工厂，Session，AppService 或 TUI 对象跨越进程边缘。目标验证了自己获准的配置一次. cwd 和家是作用域选择器，而不是两个竞争的注册表或权限来扫描任意客户端路径。

## 端口与依赖契约

可选的启动器消耗一个不可变发出的描述符，一个注入的 Hosting 进程宿主/准备端口和明确的截止时间。它提供自有的前台客户端句柄：借入的 AppClient 访问，原始子项退出观测结果，绑定编辑的诊断信息和幂等的关闭。这里的名字是设计角色；准确的实现 API 并不声称存在。

确切拥有的 ProcessLease 水管的字节适配器 reads/writes。关闭协议输入请求 G14 优雅的 EOF；它不会丢弃进程职责归属。发出负责方保留了租约，直到 wait/terminate/close 确定。完整的可执行文件请求使用管道 stdin/stdout 和一条被俘的绑定的 stderr 尾巴。Hosting 的公用准备契约必须在创建子进程前验证获准的请求；G15 不主张 H6 密封执行或沙箱处理普通安装的 Python 环境。

桥面必须尊重 Hosting 的每读和每写界限所允许的。一个最大 App 帧包含四字节帧头以及它的载荷。要么在发出前承认完整的大小，要么将序列化的帧拆分成绑定的写法，而不释放其写入方职责归属。读数同样被限制在 Hosting 的限度内。这种改编不分配无约束的中间体缓冲区或重新解释协议消息。

Shell 只收到 AppClient，选中的 mux/scope 值，支持动作事实和一个退出 - intent 回调。它不接收自有的客户端句柄，进程租约，生路径，设置管理器或 Product Session。其 UI 近似释放其逻辑附着；装配外部决定部署退出。

预定可选导入，而非当前软件包依赖：

```text
Product client composition -> apphost.launcher + harnesstui hosted shell
apphost.launcher -> Hosting public contracts + AppServer client/framing
harnesstui hosted shell -> AppClient/protocol + shared Harnesstui + TUI

AppHost core -/-> optional launcher / Product / UI
AppServer -/-> Hosting / AppService / AppHost / Product / UI
Harnesstui -/-> Hosting / AppHost / Product / AppService
Hosting -/-> AppServer / AppService / AppHost / Product / UI
```

这是父级级审批候选项，仅用于精确的 A0.5 边缘；实现必须更新准确的架构关卡，不允许一个完整的软件包到导入任意同级模块。库外观保持 lazy/default - 暗色。

### 有界的 Session 发现扩展

采摘者需要明确有类型的 `sessions/list` 操作，而不是间接文件系统读取或假设 `list_muxes` 列出可重复的会话。请求包含被接纳的作用域 kind/fingerprint，限制在 1. 64以及可选的不透明继续执行。响应包含无路径的标识，受限标题，来源作用域和 compatibility/availability 事实，加上一个可选的继续执行和明确的完整性指示。它本身不给予恢复权限；Product 在打开时重新验证选定的候选项。缺失、过期和无法找到的结果仍然不同。

AppService 消耗一个注入的窄 Product 发现端口；AppServer 只有值为 validates/encodes。服务端保留了限定的发现快照，而不是新的持久化 Session 指数。与作用域、快照修订版本和部署代次继续结合；已过期的快照明确失败，而不是隐形地重启扫描。最多每客户端有两张作用域快照，每作用域有 256 候选项使用现有的 Product 发现上限。超预算扫描明显不完整。这个契约扩展在采摘者广告发布前需要自己的编解码器，实现和测试。

## 启动、交互与收尾

1. 在终端收购前验证明确的选择和不可变发出材料。在开始任何进程之前发布一个发出尝试负责方。
2. Reserve/start 的进程到 Hosting，安装一个读取器和一个绑定的诊断负责方，然后等待 G14 准备的问候。进程活性并不意味着恢复或协议就绪状态。
3. 完成 Hello，select/create 使用已有的有类型的操作，附加通过快照屏障，然后打开终端 Shell。
4. 请求任务执行时进行 UI 投票；它从不等待一个长提示词在 input/render 循环内部。控制动作保留协议的预留槽位。
5. 在退出，隔离标记 UI 动作上取消本地的请求服务员，无需等待其远程轮次完成。最佳逻辑解析以相同的关闭预算为界；失败不跳过关闭协议输入。EOF 然后请求 G14 应用程序收尾。解决取消的本地服务员和连接读取器，然后将原始 stdout 排水给负责方。一个读取器排水口一次排水一次；在等待子项时保持 stderr 排水，所以满管不能阻碍关闭。
6. 在优雅的截止时间，发出负责方请求终止，并通过 Hosting 收获。强制退出是一种生失败事实，没有成功的语义接近。未解决的负责方仍可重试的清理债务。
7. 即使在关闭失败时，在外侧恢复终态，最终恢复路径。

启动截止时间包括冷的 Product 导入和 G13 恢复，与准备的对等方的 Hello 截止时间。默认值是完整启动的 30 秒，完整的关闭是 20 秒，其中最多关闭预算的 10 秒用于优雅的收尾。一个绝对关闭的截止时间将所有阶段都包围；重试没有重新启动经过预算。在到期，报告清理债务并保留确切的未偿 task/owner，而不是放弃它或声称树被收获。调用方可以明确授予后重试预算。重复的进行中关闭会加入相同的操作。没有防火和遗忘的进程或第二个组件同时调用终止。

没有失败或取消的变更会自动重新提交。丢失的响应有未知结果；在提供新的明确用户动作之前，获取一个新鲜的权威视图。刷新视图必须保存稳定成员标识的未提交的草稿，永远不定位，永远不恢复过期决定权。

## 呈现、范围与资源契约

托管 Shell 重用共享的会话视图。窗口选择是本地的，不能等待 RPC。成员关系变更在新鲜的屏障重排。每个成员都保留自己的定界草案和卷轴状态。

托管页脚使用现有的状态行加一个 mux 行：名称，1-基于位置，活动标记和一个优先背景标记(注意，未读输出，运行)。窄终端通过显示宽度切换，从不包装行或使终端控制序列不可信。仅在 modal/completion/composer 处理后才使用背景标签；前缀导航仍然可用。嵌入式 rendering/key 行为不变。

选择器显示 cwd 对用户家和所选的执行工作区。一个全球 Session 的历史 cwd 是描述性的，而不是可执行文件决定权。不包含 G14 标识元数据的会话记录旧版并非默默采纳。草案限于每个成员 64 KiB UTF-8 份，1 MiB 限于 Shell 份；UI 动作队列仅限于 64 条目。完全队列或预算草案明显地拒绝进一步输入，而不是放弃它。服务端 member/mailbox/wire 界限仍为独立界限；客户端准入无法扩展它们。

配置和机器资源保留现有的负责方。客户端的草稿是私有定界的运行本地的状态。提交内容属于规范 Session 决定权。Logs/traces 使用现有的可观测性吸收槽和保留策略；协议 stdout 载无诊断信息。UI 没有引入新的 Session 目录，全球缓存，注册表或服务记录。

G14 的 text/control 契约不带图像字节。G15 配置必须只发布支持动作的广告，在读取或持续图像内容之前拒绝不支持的 paste/upload。后期的图像能力需要无路径验证的传输和 Session Blob 提升；AppServer 和 UI 都不是持久化图像存储。不要将父级本地文件名传递到子项，以显示支持的附着。

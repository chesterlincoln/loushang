# HOST09 · 私有状态与项目输入的边界

整改 W-01 · AppHost 责任 · [黑盒契约](../../proposals/private-state.md) · [评审与复现](../../reviews/hosting/private-state.md)

## 来源和取舍

在已有仓库修复问题时，甲会话的日志可能包含未获乙会话授权的提示、差异和工具结果。用户即使误把那份 JSON 勾为源码，也应在显示授权、读取项目正文、写意图、准备请求或复制验证输入之前得到拒绝。选了项目子树做检索也一样。R2 P03.2、P06.1、P07.1–2 及任务 A–C 都依赖该边界。

核对指定工作树 lane/gui 的 [0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，与 R2 起点同版，相关文档无本地修改。只查阅文档。

- strategy/strategy.md、glossary/loushang-product.md 的平台和 Product 定义、architecture/architecture-overview.md 与 architecture/subsystem.md 的 AppHost 分工，将治理、产品选择和作用域生命周期分开。
- architecture/harness/workspace-tool-pack-boundary.md 的 Harness Ownership 与 Product Ownership 将通用读写执行、根选择、授权分给不同责任方。architecture/harness/sandbox-runtime-boundary.md 把沙箱注入交给运行装配。上游允许的沙箱关闭或降级不适用于 [Rust 系统约束](../../design/01-system.md)。
- 这些资料未给出本节点所需的 Linux 私有目录重叠、迁移或挂载准入协议。Rust 按 [README](../../../README.md) 的独立目录约定、[工作区授权](../../design/hosting/01-workspace.md)、[位置核验](../../design/hosting/03-identity.md)和[发现规则](../../design/hosting/05-discovery.md)设计。共同要求是装配方声明状态范围、执行方排除，具体 API、存储格式与兼容性不推广到 Python。

## Rust 31cac9ac4293fa292fc57fcd2cac6a943d28f9d3

1. F04 和 M3 修订 只证明显式准入。用新建临时合成仓库和清空的环境复跑 CLI。练习会话 old 存入 repo/state。第二次指定该目录及 state/old.json，读、可写两次均有授权展示，正常退出。只输入退出指令，原日志未变。
2. 另用公开 SDK 和自造标记文件，实测旧接口读到正文、替换差异含标记、验证预览含路径、显式授权的 Discovery 可按正文匹配并回读。禁止可见性的断言失败。没有启动验证命令，没有自动枚举、网络请求、模型外发或实际泄露的证据。
3. src/main.rs 的四端共用 src/launcher.rs。旧版先由 Workspace::open 采样，再安装清单、解析私有位置并 Session::open。src/harness/storage.rs 检查用户和权限，不能约束前面的工作区访问。src/apphost/service.rs 的 App::open 接受受信宿主绑定的产品，直接嵌入不经过 launcher。src/production/coding.rs 会使用授权名、工具读取和验证结果，根选择出现错误后仅隐藏界面文字已经太晚。
4. src/hosting/workspace.rs 已固定项目、限制相对路径和链接，未接收私有根。discovery.rs 单独打开目录。git.rs 和 create/access.rs 存在早于授权正文采样的目录访问。isolation.rs 将授权输入和系统 /usr 暴露给命令，宿主还须排除系统挂载里的状态。打开后换目录、授权后换目录、旧目录仍保留、恢复和路径别名都需要自己的反例。

## D2 补查

在 rust/main 04bdc2fbf58d156e2b0517378f957afcbd6553ab 核对上述 Rust 基线至此的 src/hosting、src/main.rs、src/launcher.rs、src/harness/storage/discovery.rs，提交树无差异。D2 继续使用 31cac9ac4 的隔离副本。上游资料及设计缺口不变。

- 在 D1 隔离副本中注入空间不足，原型返回 Denied。另取目录句柄，撤销后仍能查询元数据。两条期望正确处理的断言均失败。上一版未把进行中的检查与撤权关联，也未向宿主报告已建目录数。
- 启动路径还要区分已有会话与首次创建。按原位置重新打开会话、直接按用户路径安装清单，都无法单靠先前核对证明消费的是正确对象。设计验证采用受控部署清单、临时私有目录和离线练习。产品仍缺受信历史登记、直接嵌入与请求出站的联合准入，不能把夹具配置作为产品授权来源。

## D4 补查

2026-12-26 继续采用 D3 的同一隔离源，覆盖已有文件树与离线练习。rust/main 1ad127e76312b81039b3e09a4549603769bc00b3 的 Hosting、launcher、AppHost 和治理入口相对本基准未变，Harness runtime 与 session 的调用号查重已变。这里没有合入或验收这些变化。正式接入应在届时交付树复验治理、恢复以及模型适配器。

- 旧原型对不同拼写只比较端点。用真实嵌套目录的句柄模拟另一种名称解析结果，原判定未拒绝。未在大小写折叠卷实测。复制前撤权时能观察到副本正文。另在独立目录模拟固定句柄和空目录清理同时失败，旧判定仅返回 Io。
- 在绑定后把项目祖先别名改向另一个同名项目，实际选择 A 但展示 B，甚至用 A 的合法清单标注 B 的来源。空闲时移开状态目录仍能取得缓存视图。暂时持有者释放后仍报检查不明。这四个原型反例有直接调用证据，未据此推断产品已外发内容。

## D5 补查

2026-12-26 沿 D4 冻结工程核对交互失败。当前 rust/main 014ab9d2b224a074312b91bc7dc1ae6445b531ca 的 Hosting、启动器入口和 AppHost 对照 31cac9ac4 未变，Harness 另有会话、模型输入与技能资源改动。本原型不包含那些更新，未给出当前全仓结论。

实际离线 CLI 在就绪后移走活动或保留根，旧版均退出 2，却只显示内部错误 application Denied。用户不能据此判断是失去写权还是需要复核原位置。等慢响应已记录请求，分别断开标准输出和标准错误再触发反馈，旧版均退出 101。进程退出后重开可以重新取得文件锁，这不能证明主动等待过原任务和清理结果。

因此受信启动器要在主动撤权前保存位置核对的结果。输出通道失败也必须进入同一个收尾路径。超时报告本身可能写不出，等待工作和确认释放不能取决于报告成功。受信侧给出恢复提示，对失权页面继续隐藏内部原因。

## D6 补查

2026-12-26 在 D5 同一隔离工程内沿用 lane/gui 的职责依据。当前 rust/main b0d323872e526eaed15c08011b171eb8609a06b0 的 Hosting、AppHost、启动器和终端等相关入口对照 31cac9ac4 无已提交差异。原型仍固定原有依赖，不覆盖后续其他模块和本地并行修改。

本机 HTTP 的一次性票据、控制权和私有目录有独立的有效期。移动状态目录后，D5 在换票前、视图已遭拒后再取消、操作与应答之间失效三个时点都能给出错误的 200。内部停止必须仍可用，只有受信写主能操作。不能靠禁止停止来代替对外发权和应答时的核验。

本机管道输入无效 UTF-8，D5 在就绪时返回 0，在慢响应中返回 1，与正常 EOF 相同。收尾等待本身无法恢复读线程已丢弃的错误。原型帮助还宣称练习不摘录历史，却接受相反的选项组合。这里修订本地验证夹具的交互契约，不据此修改两版产品的历史授权范围。

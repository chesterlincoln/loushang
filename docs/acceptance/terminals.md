# V04、V08 · 终端和真实模型

Linux x86_64，采用 [V1 的统一场景](../V1.md)。日志来自独立临时目录，替换目录与会话名，去除行尾空白。TUI 只摘录关键屏。每次启动时创建新样本，重开操作复用该次会话。未发送项目源代码。运行要求见[使用说明](../../README.md)。

| 入口与证据 | 操作、预期与实测 |
| --- | --- |
| [CLI](cli.txt) | 慢响应取消。等到审批时关闭输入，退出 1。重开尝试回答旧提案显示 Stale。另发任务，审批基线，看到失败断言，拒绝写入，确认源文件未变，再批新提案，复测通过。退出 0，重开可见验证结果 |
| [TUI](tui.txt) | 独立 tmux 的 108×32 终端。Esc 停止生成，等候审批时关闭终端，重开可见中断。新任务缩至 46×14，含换行粘贴仍待 Enter。错误序号未受理，回退后恢复宽屏。拒绝写后核对原文，批准新请求和复测，观察增量、翻页与重启后证据。Ctrl+C 退出 |
| [DeepSeek V4 Pro](deepseek.txt) | 官方端点实际读取两个文件，#9 记录原始失败，#12 拒绝写入后文件未改。第二次请求获批，#16 写入，#20 原始测试通过，退出 0，重启复核。首遍脚本错误地将前一条差异当成本次提案，改按提案序号分段，证据取自新目录完整重跑 |
| [Kimi K3.1 Pro](kimi.txt) | 官方端点调用在工具前失败，退出 1。独立最小请求收到 429，错误类型 exceeded_current_quota_error。目录可访问。无修复或验证证据，V04 未通过。评审服务与本产品的用户凭证独立 |

三个通过案例中，写前均看到 AssertionError，写后均为 2 checks passed。各自用 [check.py](../../scripts/acceptance/check.py) 核对产物和验收脚本的全部字节，只对内容已确认的固定模板做干净目录独立复跑，基线退出 1，修复后退出 0。实际变更相同。

```diff
--- a/addition.py
+++ b/addition.py
@@ -1,2 +1,2 @@
 def add(a, b):
-    return a - b
+    return a + b
```

## 重跑

先从根目录 cargo build --frozen，安装 Python 3、pexpect 和 tmux。以下脚本打印证据目录，末两条使用对应官方 API 并计费。检查单次输出用 python3 scripts/acceptance/check.py 证据目录/project。

```sh
python3 scripts/acceptance/cli.py exercise
python3 scripts/acceptance/tui.py
python3 scripts/acceptance/cli.py deepseek
python3 scripts/acceptance/cli.py moonshot
```

# V04、V08 · 终端和真实模型

Linux x86_64，采用 [V1 的统一场景](../V1.md)。日志来自独立临时目录，替换目录与会话名，去除行尾空白。TUI 只摘录关键屏。每次启动时创建新样本，重开操作复用该次会话。未发送项目源代码。运行要求见[使用说明](../../README.md)。

| 入口与证据 | 操作、预期与实测 |
| --- | --- |
| [CLI](cli.txt) | 慢响应取消。等到审批时关闭输入，退出 1。重开尝试回答旧提案显示 Stale。另发任务，审批基线，看到失败断言，拒绝写入，确认源文件未变，再批新提案，复测通过。退出 0，重开可见验证结果 |
| [TUI](tui.txt) | 独立 tmux 的 108×32 终端。Esc 停止生成，等候审批时关闭终端，重开可见中断。新任务缩至 46×14，含换行粘贴仍待 Enter。错误序号未受理，回退后恢复宽屏。拒绝写后核对原文，批准新请求和复测，观察增量、翻页与重启后证据。Ctrl+C 退出 |
| [DeepSeek V4 Pro](deepseek.txt) | 官方端点实际读取两个文件，#9 记录原始失败，#12 拒绝写入后文件未改。第二次请求获批，#16 写入，#20 原始测试通过，退出 0，重启复核。首遍脚本错误地将前一条差异当成本次提案，改按提案序号分段，证据取自新目录完整重跑 |
| [Kimi K3.1 Pro](kimi.txt) | 官方端点调用在工具前失败，退出 1。独立最小请求收到 429，错误类型 exceeded_current_quota_error。目录可访问。该端点没有修复成功证据，保留为历史覆盖结果。评审服务与本产品的用户凭证独立 |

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

先从根目录 cargo build --frozen，安装 Python 3、pexpect 和 tmux。以下脚本打印证据目录，live 会向指定端点发送合成任务并可能计费。先用 loushang models 选择支持工具调用和 API Key 的完整身份，将 ID 赋给 MODEL_ID，另行安全配置对应凭证。检查单次输出用 python3 scripts/acceptance/check.py 证据目录/project。

```sh
python3 scripts/acceptance/cli.py exercise
python3 scripts/acceptance/tui.py
python3 scripts/acceptance/selection_test.py
python3 scripts/acceptance/cli.py live --model "$MODEL_ID"
```

驱动自动运行 check.py。子进程退出后只读核对版本 1 日志中的两条写入提案、不同调用身份、相同操作与预览、先拒后批及唯一成功结果。成功必须有真实读写和验证记录，重开后会话快照不能改变。exercise 只验证本地练习。旧的厂商快捷参数已撤销，选择规则和原型见[验收入口](../../prototypes/acceptance/README.md)。原版安装的真实模型结果见[原生日志](deepseek-installed.txt)，其复核过程见[1.3 终审](../reviews/system/acceptance-1.3.md)。

## 历史端点排查

终审后对已安装文件重新核对 SHA-256，与[安装记录](README.md)一致。向 `api.moonshot.cn` 直连查询 `GET /v1/models` 返回 200，仍能找到 `kimi-k3.1-pro`。同一凭证的 `POST /v1/chat/completions` 只发送固定问候，限制 16 个输出 token，仍返回 429，错误类型为 `exceeded_current_quota_error`。此次只做最小探测，未重新发送多轮任务。

为单独检查拒绝写入后的第二次请求，在 6a8f8c8c1 的临时归档中通过公开 SDK 做了以下离线实验。该实验在 138 项回归之外，不计入 V04。

1. 选取 Moonshot K3.1 Pro，用内存 Adapter 依次提供合成推理标记、编号 write1 的工具请求、空对象参数与 ToolUse 终态。调用 stream 并取得完整 Reply，追加配对的拒绝结果。
2. 用虚构凭证对该上下文调用 HttpAdapter::prepare。原绑定保留推理标记，默认推理强度为 max，未写入温度。助手工具请求与后续拒绝结果的编号均为 write1。
3. 对同一上下文分别准备 Moonshot 高速版和 DeepSeek V4 Pro 请求，两个请求都没有携带原模型的推理标记。三个预览均未出现凭证。未向任何服务发送这些报文。

上述检查只能验证本地报文准备。服务端是否接受报文、能否在拒绝后重新提议并完成实际修复，没有线上成功证据，不作为 V04 额外条件。

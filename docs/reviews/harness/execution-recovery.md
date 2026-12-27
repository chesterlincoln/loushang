# HA05 · 受管会话的原执行方凭据

[基线与旧行为](../../baseline/harness/execution-recovery.md) · [K1–5](../../proposals/execution-recovery.md) · [原有结清协议](../../design/harness/06-settlement.md)

**D1 旧制复核沿用，I1 尚未通过。** 2026-12-27 07:22 UTC，/root 复核 HA05-D1 的 001–043。作者 /root、独立 ha05_a133、ha05_b133 和变更前各自经 MCP 返回的 DeepSeek、Kimi 全部明确通过同版设计。逐件重新核对行数、原始字节摘要、实际输入和回执，回读 R2/reviews.zip。仅限单进程内受信装配、单写者串行工具，未验收正式集成、跨进程恢复、插件或 UI。

## 依据与处理

1. **K1–3。** 受管 App 实测旧版实际执行后失权，重开时只能看到未决，原执行方无法再领取原件。选择在移交前注册、每次新批准后保留单个原件、收到 Result 确认后清槽。凭据不授予执行权。否决由客户端补签、从文本推断终态或从日志重发。原型三项自测、十二项契约、三项示例测试、两种执行者和十项误用编译反例仅验证此契约。
2. **A1、A2、B3。** 运行器实际复制自 AP07-I2，与 AP07-D2 的工具、离线依赖和脚本逐件相同。首次合并统计遗漏 main 与 Worker 的命中，重用原四份制品和 profile 分开导出后按源码行取命中并集。contract.rs、lib.rs、recover.rs 依次为 277/279、288/294、166/166，最高 CRAP 9。原 LF 不作唯一行分母。Dryer 报告的两个同形故障开关意图不同，原型维护者保留独立名称。内部测试模块未列入相似度结论。变异仅实测并检出所选 9/62，不能外推。
3. **B1、B2。** 写权优先，失权先报 Io，有资格时才检查是否可提取。实现由 Harness 验证放弃与存入的时序、失权优先级、不可再领取、原锁释放及迟到清理。入口须标明必须保管，存入后丢失不能撤销已交付的操作。
4. **A3、B4 与两份历史外评。** 采纳 K4、K5 实施责任。受信宿主须按独立记录源核对批准、调用、实际启动、终止与清理，未知时保留未决。验证执行中撤权后同号重试只结清一次、明确未交付与已落盘但丢回执的区分。未确认时保留原件或同一确认，禁止误签。与 G3、T3 合版复核之前，不关闭受管恢复或产品验收。

## 归档

路径相对 R2。完整行区间、决策和材料对应关系见 ranges.txt。request.txt 含冻结原文，前缀与正文拼接为变更前外部评审输入。评审者原文记录身份、时间、独立性、角色和实际覆盖。

```text
e67ae6f74cb29deb249f921d3264a93c635007825c5542e8847af62d0ff5575a  HA05-D1/ranges.txt
4cbc1642bb0154bfe51d0a2e4c455ebd02620f940d24d4652f207a3337064574  HA05-D1/request.txt
871f131737d1516465580af1680424198a8192c602593f007ea380acf6907aca  HA05-D1/self.md
234ce79bfee3158b99f81136d32367af8e1cee2c256a81a93ad01ddf1b651cb7  HA05-D1/design-a.md
d90588ecd13e03f9967db461e895acf66a9fb110d80435078cebb5729bb85210  HA05-D1/design-b.md
acc9759a8f32734479d8b992855d455bb80f8fa7db00694815943f223bfab5af  HA05-D1/mcp/full-01.prefix
652c247fef7e32e62a9e1dd5f4bc6d79561488164aa8a76f0cca6e60226bde65  HA05-D1/metrics-recheck.sh
4155425cad4e946d4b5d4fd598366c8a5aec845a3aa81f6ab2e1611fa07aa3dd  HA05-D1/metrics-recheck.log
15461632183ecd7ff4c8f29333592d3b2b07884f8a3958d923af9a5bf26d0049  HA05-D1/union.py
3e1111132d99fa0864bf6d8950b70311aecc4264821d2315fe69eb821e6d7ad2  HA05-D1/updated-cov.log
1ae454a1bb98b5fb120d66bfc6e6bfdbc83b3fb3a5cb49eeff266afd3f9303c5  HA05-D1/mcp/full-01-deepseek.md
a9130f368d44c3bd385596ccfd7ffd9a3fd4c160ac105100fb87a538824d3331  HA05-D1/mcp/full-01-kimi.md
f08ab8f8b64c8ce3c2a472ca70fbb05d319eff8c7d58da86517910092be00d56  check-three.py
ef33a279dd07bdd1e81b98cc6cb8a499c45495af367d0392461ef953b0039190  three.log
```

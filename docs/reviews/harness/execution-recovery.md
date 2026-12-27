# HA05 · 受管会话的原执行方凭据

[基线与旧行为](../../baseline/harness/execution-recovery.md) · [K1–5](../../proposals/execution-recovery.md) · [原有结清协议](../../design/harness/06-settlement.md)

**D1 旧制复核沿用，I1 同进程实现通过，尚未合入。** 2026-12-27 07:22 UTC，/root 复核 HA05-D1 的 001–043。作者 /root、独立 ha05_a133、ha05_b133 和变更前各自经 MCP 返回的 DeepSeek、Kimi 全部明确通过同版设计。逐件重新核对行数、原始字节摘要、实际输入和回执，回读 R2/reviews.zip。仅限单进程内受信装配、单写者串行工具，未验收正式集成、跨进程恢复、插件或 UI。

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

## I1 · 受管执行的本机实现

作者 /root 负责集成，ha05_app、ha05_external 编写受管及下游测试与示例。作者自评后，独立委派 ha05_a138、ha05_b138、ha05_c138 和 ha05_d138。2026-12-27 UTC，五席分别明确通过同一冻结版 001–077 的 K1–5。独立评审只静态核对原件，未实际操作产品界面。**此候选位于隔离树**，以 0fbd9d146、AP07-I2 的 28 件和 I1 的 12 件叠加。尚不能将其写为当前分支已具备的恢复能力。须在 AP07-I3 合版中保留 HA02，复验受管写者与装配端再审。

- K1–3。原写者在空闲时注册，监管者独占入口。原件在新批准后、通知前保存，确认结果后、通知前清除。会话字段顺序保证释放磁盘锁后才允许取件。放弃、重复注册、持有原件时的错误尝试和旧写者失效都不能产生第二份。手工批准路径未变。
- K4–5。六个测试程序中 96 项通过。故障副本在持久发布已核验后模拟丢失 Result 回执，重开后只有原结果，无重复结清和效果。已撤权但有清理证据时结清一次，缺证则保持未决。独立 SDK 三项消费、两项示例测试和两种实际投递通过，11 项编译误用按预期拒绝。另有独立 AppHost 四项消费与阅读室示例。五个登记或清槽变异均被行为断言检出。
- A1、C1、D-L1。宿主在授权和执行源一致时才可使用此入口。示例释放临时目录，不提供长期记录。进程退出、跨会话记录混用或原件丢失不授权补造。并行化、持久接管和生产插件接入时由宿主重审。
- A2、B-L1–2、C2、D-L2。拆分执行与记录后 CRAP 分别为 7 和 4，旧 Session::transition 仍为 45.8，由 HR06 复查。原始示例覆盖须以独立同版客户记录为准。复审后补核故障树与交付树的治理文件摘要一致，源码和测试只差注入位置及测试探针。工具包与 AP07-I2 一致。此复核记录于 fault/verification.txt，未冒充送审时已附的输入。改变提交路径、测量或工具链时重新固定全部输入。
- A3、B-L3、C3、D-L3。真实部署、远端行为、产品视觉与四端操作由应用汇合及最终验收另证。没有以本轮集成或旧版实操替代。

```text
a885b9786c9bd401edf3c741b7313493d328c87e08cb5cb1e0f219f05455891b  HA05-I1/request.txt
ff540e2dbce4f2efee723ba6e4ddc8290ccbc1e91dd691fc36a7539216c7d9a6  HA05-I1/manifest.txt
04d98664b1deb03d6df0ec719a9bc2e2f5f2ed1fb1ce295cbd975ddd9ed8437b  HA05-I1/self.md
fb0f8e4585a0337c5f06806737de766a6b00e4928055c93c759f4f72662b45a3  HA05-I1/implementation-a.md
6d8253d97c0984fd63767e86b34e42aa20dd29656c947a642e5e1637d85bc2f0  HA05-I1/implementation-b.md
f8d32b49641f0a1b9261b6ed2da4093a484b0c19bb67e0df21ab56e33db7aee8  HA05-I1/implementation-c.md
fb8aa5a94104517d27406cbe3519210fcaec41d2578560febc14efa4e39b10ff  HA05-I1/implementation-d.md
374ba4964229e4ab558bcb397549d92957e62f7d17466f038b1840e105490a9e  HA05-I1/fault/verification.txt
```

## 与受管应用汇合

[AP07-I3 联合实施](../apphost/local-binding.md)核对 K1–5 与 G3、T3 的同版本受管调用。实际审批后撤权、确认未投递和存储成功后丢回执均已实测。历史原件见 034、038 和 177–181。限制在本机同一进程的原执行者登记，跨进程恢复和真实执行记录仍未验收。

# V04 验收入口

## 设计自评

Codex 核对用户最新范围。以前的厂商快捷参数使验证代码固化了评审方名单。以完整身份交给原启动器，避免在脚本中实现另一套目录或凭证解析。脚本只负责合成任务，不能修改产品的授权。缺少 ID 和非法模式必须在启动前拒绝。原型验证了参数边界，未证明送达、差异或模型成功。需保留实际文件检查、重启证据和不匹配时的失败结果。原型命令见 README。

## V13-selection-D 送审清单（SHA-256）

```text
b432d1eff408a2dc77f251a8910430701d917c804b32bc4f7159765f3a5bcb3a  docs/V1.md
0869d0088c2573a1470e3c3031d3c38bde4fc57da05995aeafcfb7b2d104a50d  prototypes/acceptance/README.md
1ec707b612f00e54d73aea3c7a1330811bcfd89ab43cb6b1820ada9312c5c38f  prototypes/acceptance/cli.py
8c6775447b0e72afa7c53241c110ec116e1da18c8bd0d9a44a1ed04b7cf4a1ef  scripts/acceptance/selection_test.py
9edd3dbe6e67237aa6f21a5b2bc0ba6775f32ea3a67fcbd89e76c7daaf1a937a  /tmp/ls-v13-probe
```

DeepSeek 与 Kimi 经各自 MCP 独立审查，均无设计阻断。两方建议核对完整参数，Kimi 另建议测试旧快捷名拒绝、明确使用提示与失败语义。采纳，补充正式驱动向量、重复 ID 与旧模式的负例。脚本使用运行时校验，禁止优化模式跳过断言。真实记录与离线测试分别归档。

## 实现自评

Codex 对照同一原型和正式驱动。正式选择必须有且仅有一个完整 ID，拒绝缩写和练习夹带模型。合成模板由产品生成，check.py 仅在字节匹配时执行独立的固定样本。复测会话只读重开及批准前未修改。未知 ID 初试输出 pexpect 堆栈，已改成说明与日志路径，复验退出 1，无 PASS。真实模型结果仍来自相同安装程序的原始日志，未为修改脚本重复消耗模型额度。新测试加入离线 CI，未推送。

## V13-selection-I 送审清单（SHA-256）

```text
0869d0088c2573a1470e3c3031d3c38bde4fc57da05995aeafcfb7b2d104a50d  prototypes/acceptance/README.md
185432a3e0b491d138d5fd99f21787451931c74b0bb7810826eeb34be6749773  scripts/acceptance/cli.py
3987fc143fbd99600e0999bc99738481aacca3d08bcf538ce3f28198a40260f0  scripts/acceptance/check.py
18eed8fbea44709f08c3168956a66b16b4a0d88e6eff56b3c1399c92a1e6754b  scripts/acceptance/selection_test.py
ea4e88c2cea9265bef951f707f3005c7618a397bac73585df90ca0cbedb2075e  /tmp/ls-v13-script-report
```

DeepSeek 指出旧脚本若循环超限或出现失败提示，仍有机会进入后续成功检查。实际 CLI 多数失败状态返回非零，依赖退出码推断完成仍不够严格。采纳为验收阻断。Kimi 认为现有组合验证可继续，建议拒绝后断言提案身份更新，已采纳。按正式终端输出检查有序 Complete、验证状态和重启后的相同证据编号。增加成功、仅有助手文字、终止、凭证不足、审批上限等独立进程测试。Codex 复核，重启状态和文件独立复测仍为必要条件。

## V13-selection-I2 送审清单（SHA-256）

```text
a4fc68a39d965c3d8950330ba025d6e6cea488a86466f24512e04d4ac87fe880  scripts/acceptance/progress.py
bb4e2d36bafd17259c6a562bea96e5c80e78588fc13f3848e7d401a4f964bec7  scripts/acceptance/cli.py
6e0c6fdcf3910f86f1de7a67e55e6606c63f11fb18bd3dbf6fa49547c1cf6162  scripts/acceptance/selection_test.py
fd8032d0c20dd7da9c093edc93384b4790613afc756035982d985f9939892bf4  /tmp/ls-v13-finalcheck
```

复审中 Kimi 确认未取得终态或超限的路径已关闭，建议以后补分片和信号场景。DeepSeek 指出审批序号与协议工具调用 ID 不等价。Codex 核对 governance::call_key，第一段绑定调用 ID，第二段绑定操作。采纳为证据修订。新增对退出后日志的只读核对，确认两个 write 的调用身份不同、操作与预览相同、决定先拒后批、仅获批项出现一次成功结果。仅对测试用临时状态检查，审批仍走 UI。对原生运行和练习运行都已核验，另用内存变体证实可检出复用、错改和重复结果。

## V13-selection-I3 送审清单（SHA-256）

```text
54fe85c28225cb5351fc330da021cf4df93ff6f57aa0c56ae2c5364aa120a336  scripts/acceptance/check.py
4d80b1bac5e56a1e5873540f217b4303e9498e7c0a5614c470dc541254977435  scripts/acceptance/cli.py
a4fc68a39d965c3d8950330ba025d6e6cea488a86466f24512e04d4ac87fe880  scripts/acceptance/progress.py
ce2ca4cbb986d6011974fc4e8a20b1dc9ae3509563cd1b9b5b768ff04672259d  scripts/acceptance/selection_test.py
f08597b5ccd5065d634991421c96daa1102a74d25f1775ee6c063e07d0765cc8  /tmp/ls-v13-call
```

## 实现结论

在 I3 相同快照上，DeepSeek 与 Kimi 分别经 MCP 确认调用身份、相同编辑、拒绝不改、单次执行和独立验证符合要求，无阻断。DeepSeek 建议明确比较审批与执行顺序。Codex 追加核对真实、练习两份日志，分别为提议、拒绝、重提、批准、执行 #10/11/13/14/15 和 #17/18/20/21/22。脚本通过有序 CLI 文本及批准后唯一 Result 验收，未新增日志排序接口。Kimi 建议扩大在线样本，作为后续覆盖。

原型与正式选择契约、终态与审批上限、日志反例、未知模型失败、正式 exercise、独立 check.py 和 Ruff 均通过。历史原生任务只读复验通过，未声称使用新脚本再次联网。三方完成两轮及定向复审，验收驱动可以交付。运行步骤见[终端验证](../../acceptance/terminals.md#重跑)。

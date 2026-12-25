# U01 · 启动和终端评审

## 设计自评

Codex 按产品需求区分模型目录、实测提供商与离线训练。用户输入明确的审批序号，界面只解析意图，不越过服务的最终授权。原型验证共享文字命令、帮助投影与控制字符转义。2 项、示例和 Clippy 已通过。真实 TTY、流式与调整大小、粘贴保护、EOF、模型凭证与实际沙箱需正式实测。

## U01-D 送审清单（SHA-256）

```text
f6b59d0450208686331373c6ef3706ba3b87956793ee47d6bceb9f876f1c52fd  docs/proposals/clients.md
207416d8fba77d6a291b203e3afdd45a8a29822d159e3c770e671ca5d366046d  /tmp/u01-proto.rs
9d0c6e91109ded14e52c5d0073c1ee3d501d19bdc1409b24ab647a9feb2dc589  /tmp/ls-u01-d.txt
```

DeepSeek 和 Kimi 确认按序号决定与控制字符转义符合原型范围，无设计阻断。Codex 采纳实机窗口、粘贴、多行与关停验证，进入启动器与终端实现。

## 实现自评

Codex 实查 model 列表、CLI 输出、TUI 尺寸与控制符。CLI 增量在落盘后重复显示，已改为续写未展示部分并附序号。TUI 粘贴换行不触发 Enter，输入错误可回退，审批编号常驻。针对真实断线补 CLI EOF 和 TUI 意外中断重开。两项契约、示例、定向 Clippy、合成练习两端实操及独立复跑通过。外部 SDK 凭证仍需 SDK 注入。练习只处理固定任务，不能当模型能力测试。Web 和桌面另审。

## U01-launcher 送审清单（SHA-256）

```text
f0614903bbd2770f5db6e3d761c8383a39f4e3fdd6de250cf081f4ad7ab23795  /tmp/ls-review-launcher
```

## U01-tty 送审清单（SHA-256）

```text
51de521fee2b406e4c2500e7074528a791b0623c200d3c632505fe9f843c6082  /tmp/ls-review-tty
```

launcher 两方关注端点展示和独立验证结果。原始 ID 内有厂商与逻辑端点，补基础 URL 便于核查。原摘要把预期断言失败简写为 FAIL 引起误读，三份独立副本检查均退出 0，补送证据。DeepSeek 另要求验证目录隐私和命令路径，实际已由 Storage 与 Workspace 校验，新增无环境变量的真实进程测试已通过，明确 --check 后续参数全部归固定命令。第三方令牌只支持 AI SDK 注入，启动器不会新建无法调用的会话。

## U01-launch2 送审清单（SHA-256）

```text
e8fde3d312b188c1270a198234c705cceb899f99cb044ba9337bbe4e109cbd38  /tmp/ls-review-launch2
```

## U01-screen 送审清单（SHA-256）

```text
b4667e51ced64e5e416ca30cdce140d2f0d6da44b43bfac80be08f005202d2c5  /tmp/ls-review-screen
```

launch2 两方均确认基础 URL、路径、目录和独立复跑通过。tty 的 DeepSeek 无阻断，Kimi 只对与 launcher 相同的 FAIL 字样存疑，按 launch2 复验关闭。已补 CLI EOF、错误序号及非零退出、TUI Ctrl+C 实操。

## U01-exercise 送审清单（SHA-256）

```text
415a9a117fcf40171a5df737ed44b62977f5b13cc57598dd188f2bde780a4e9f  /tmp/ls-review-exercise
```

screen 与 exercise 两方均认可终端清理、粘贴、连接中断、拒绝重申和独立复跑。Codex 核对练习仅从 addition.py 读取来产生固定调用，测试授权另由实际命令使用。真实 DeepSeek 的两个读取见日志。极小终端、复杂组合输入、慢响应窗口后的长时间观察留作后续。两轮完成，证据见[验收](../../acceptance/terminals.md)。

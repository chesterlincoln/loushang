# HR14 · 已受理的补充能否进入下一次实际准备

用户在整理分馆清单时先排入“随后校对页码”，又补充“只列开放的分馆”。希望先修订清单，再核页码。若补充已写入会话但准备失败，接管者应该看见原始位置和未完成事实，不能靠再问模型判断。

2026-12-27 核对 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture。agent/README.md 第 130–136、153–160 行区分当前任务补充和结束后追加，并允许按项或批量处理。harness/application-input-runtime-boundary.md 第 14–36 行区分排队、唯一消息提交和投影。只看公开设计，没有借用上游实现或测试。这里选择每次一条，先检验边界和故障归属。未验证批量输入。

Rust 现状见 base.txt。src/agent/drive.rs 的 Boundary 先查 Mailbox，再查 Steering，必要时才查 FollowUp。邮箱本次有通知也不能推断本轮不会再检查补充。src/agent/mod.rs 的 Host::accept_input 承诺下一次准备会包含新增记录，缺省返回 false。src/harness/runtime.rs 的 Driver 目前未覆盖该方法，只在内存依次追加回复和工具结果。src/harness/session/inputs.rs 只处理受理与撤回。HR09-D4 的隔离副本可把一条提交写进主日志，HR12 取件本身不能满足 Host 的承诺。HR13 的专用短文本试验与主日志方案不共享格式，不能叠加为两个提交点。

本实验将当前 AI 与 Agent 接到 HR09-D4 的独立 SDK，用真实 Agent 决定何时接受用户追加。检查公开接口能否在不增加第二个循环的前提下把排队和下一次模型准备连起来。仅本机单写者、同一原始绑定和短文本，不启用系统通知与工具，不假设被取走的条目已发送。后续工具场景必须从原始调用与配对回执还原，不能用会话里存放的调用标识猜测参数。

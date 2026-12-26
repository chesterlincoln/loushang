"""Read the CLI's final status or next approval, never accept assistant prose alone."""

import pexpect


def progress(child, answered):
    which = child.expect(
        [
            r"\r?\n请核对本次操作 +· 核对提案 #(\d+) 后输入",
            r"\r?\n#\d+ 结束  Complete\r?\n\r?\n本轮已结束  (修复已验证 · 基线 #\d+ · 复测 #\d+) · 输入任务",
            r"\r?\n(?:未完成 · |请检查模型凭证|已停止 |本轮已结束 )",
            pexpect.EOF,
            pexpect.TIMEOUT,
        ]
    )
    if which == 1:
        return None, child.match.group(1)
    if which == 0 and answered < 10:
        return child.match.group(1), None
    child.close(force=True)
    raise SystemExit("审批超限或未取得本轮验证结果")

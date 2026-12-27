"""Run next to the unmodified receive-lab run.py and wire.py, in isolation."""
from pathlib import Path
import signal
import sys

if not __debug__ or not sys.flags.isolated:
    raise RuntimeError("use python3 -IBu experiment.py")
sys.path.insert(0, str(Path(__file__).resolve().parent))
import run
import wire

A = '{"file":"乙'
Z = '{"file":"甲'
END = '.md"}'
TOOLS = [("z", {"file": "甲.md"}), ("a", {"file": "乙.md"})]


def chat(case):
    def tool(index, args):
        return dict(tool_calls=[dict(index=index, function=dict(arguments=args))])

    def start(index, key, args):
        return dict(tool_calls=[dict(index=index, id=key, function=dict(name="read", arguments=args))])

    chunks = [
        dict(content="核"), start(7, "a", A), dict(content="对"), start(3, "z", Z),
        dict(reasoning_content="比"), tool(3, END), dict(content="！"), dict(reasoning_content="较"),
    ]
    if case != "half":
        chunks.append(tool(7, END))
    frames = [dict(choices=[dict(delta=c)]) for c in chunks]
    frames[-1]["choices"][0]["finish_reason"] = "tool_calls"
    return [*frames, "[DONE]"]


def responses(case):
    def delta(kind, pos, text, **fields):
        return dict(type=f"response.{kind}.delta", output_index=pos, delta=text, **fields)

    def start(pos, key):
        item = dict(type="function_call", id="item-" + key, call_id=key, name="read")
        return dict(type="response.output_item.added", output_index=pos, item=item)

    frames = [
        delta("output_text", 0, "核", item_id="x"),
        start(7, "a"), delta("function_call_arguments", 7, A),
        delta("output_text", 1, "对", item_id="y"),
        dict(type="response.output_text.annotation.added", output_index=0,
             item_id="y" if case == "misplaced" else "x"),
        start(3, "z"), delta("function_call_arguments", 3, Z),
        delta("reasoning_text", 2, "比"), delta("function_call_arguments", 3, END),
        delta("output_text", 1, "！"), delta("reasoning_text", 2, "较"),
    ]
    if case != "half":
        frames.append(delta("function_call_arguments", 7, END))
    return [*frames, dict(type="response.completed", response=dict(status="completed"))]


def messages(case):
    def start(index, **block):
        return dict(type="content_block_start", index=index, content_block=block)

    def args(index, text):
        return dict(type="content_block_delta", index=index,
                    delta=dict(type="input_json_delta", partial_json=text))

    frames = [
        dict(type="message_start", message={}),
        start(0, type="text", text="核"),
        start(7, type="tool_use", id="a", name="read", input={}), args(7, A),
        start(1, type="text", text="对"),
        start(3, type="tool_use", id="z", name="read", input={}), args(3, Z),
        start(2, type="thinking", thinking="比"), args(3, END),
        dict(type="content_block_delta", index=1, delta=dict(type="text_delta", text="！")),
        dict(type="content_block_delta", index=2, delta=dict(type="thinking_delta", thinking="较")),
    ]
    if case != "half":
        frames.append(args(7, END))
    frames.extend(dict(type="content_block_stop", index=i) for i in [0, 1, 2, 3, 7])
    return [*frames, dict(type="message_delta", delta=dict(stop_reason="tool_use")),
            dict(type="message_stop")]


def full(path):
    if path == "chat/completions":
        body = wire.chat("tool", TOOLS, False)
        body["choices"][0]["message"].update(content="核对！", reasoning_content="比较")
    elif path == "responses":
        body = wire.responses("tool", TOOLS, False)
        body["output"][:0] = [
            dict(type="message", content=[dict(type="output_text", text="核对！")]),
            dict(type="reasoning", content=[dict(type="reasoning_text", text="比较")]),
        ]
    else:
        body = wire.messages("tool", TOOLS, False)
        body["content"][:0] = [dict(type="text", text="核对！"), dict(type="thinking", thinking="比较")]
    del body["usage"]
    return wire.dump(body).encode()


def payload(path, case, stream):
    if not stream:
        return full(path)
    frames = {"chat/completions": chat, "responses": responses, "v1/messages": messages}[path](case)
    if case in wire.cuts:
        frames.pop()
    return "".join(
        "data: " + (v if v == "[DONE]" else wire.dump(v)) + "\r\n\r\n" for v in frames
    ).encode()


def verify(products, prefix):
    cases = ["half", "eof", "broken", "ok"]
    plan = []
    for path in wire.apis:
        if path == "responses":
            plan.append((path, "misplaced", True))
        plan.extend((path, case, True) for case in cases)
        plan.append((path, "ok", False))
    code, seen, out = run.trial([products["matrix"], "--exact", "matrix", "--nocapture"], prefix)
    assert code == 0 and seen == plan, (code, seen)
    assert "1 passed; 0 failed;" in out and out.count("checked ") == 13
    print(prefix, out)
    demo = ["misplaced", "half", "broken", "ok"]
    code, seen, out = run.trial([products["read"]], prefix)
    assert code == 0 and seen == [("responses", c, True) for c in demo], (code, seen)
    assert out.splitlines() == [
        "本地 标注错位 预览 1 项，待审 0 项", "  协议错误，丢弃预览",
        "本地 缺半批 预览 2 项，待审 0 项", "  协议错误，丢弃预览",
        "本地 断流 预览 2 项，待审 0 项", "  送达不明，先查原请求",
        "本地 完整回复 预览 2 项，待审 2 项", "  整批待审批，尚未执行",
    ]
    print(out, end="")
    print(prefix, len(plan), "contract requests,", len(seen), "example requests")


if __name__ == "__main__":
    signal.signal(signal.SIGALRM, run.expired)
    # Replace only the response samples in this disposable, serial process.
    run.cases = ["misplaced", "half", "eof", "broken", "ok"]
    wire.body = payload
    products = run.build()
    for prefix in ("one", "two"):
        verify(products, prefix)

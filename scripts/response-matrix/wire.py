"""固定响应。只使用受控样本，不读取任何真实请求生成的值作为回答。"""

import json

if not __debug__:
    raise RuntimeError("assertions required")
apis = {
    "chat/completions": "openai-completions",
    "responses": "openai-responses",
    "v1/messages": "anthropic-messages",
}
cases = ["text", "wrong", "length", "eof", "broken", "tool"]
cuts = {"eof", "broken"}
text = "已核对"


def dump(x):
    return json.dumps(x, ensure_ascii=False, separators=(",", ":"))


def chat(case, tools, stream):
    reason = {"text": "stop", "length": "length"}.get(case, "tool_calls")
    usage = dict(
        prompt_tokens_details=dict(cached_tokens=4),
        completion_tokens=5,
        completion_tokens_details=dict(reasoning_tokens=2),
        total_tokens=17,
    )
    items = [
        dict(id=k, type="function", function=dict(name="read", arguments=dump(v)))
        for k, v in tools
    ]
    if not stream:
        msg = dict(content=text) if case == "text" else dict(tool_calls=items)
        return dict(
            choices=[dict(message=msg, finish_reason=reason)],
            usage=dict(usage, prompt_tokens=12),
        )
    chunks = []
    for index, item in enumerate(items):
        raw = item["function"]["arguments"]
        item["function"]["arguments"] = raw[:5]
        chunks.extend(
            [
                dict(tool_calls=[dict(item, index=index)]),
                dict(tool_calls=[dict(index=index, function=dict(arguments=raw[5:]))]),
            ]
        )
    frames = [dict(choices=[dict(delta=x)]) for x in chunks or [dict(content=text)]]
    frames[0]["usage"] = dict(prompt_tokens=12)
    frames[-1]["choices"][0]["finish_reason"] = reason
    return [*frames, dict(choices=[], usage=usage), "[DONE]"]


def responses(case, tools, stream):
    finish = dict(
        status="completed",
        usage=dict(
            input_tokens=12,
            input_tokens_details=dict(cached_tokens=4),
            output_tokens=5,
            output_tokens_details=dict(reasoning_tokens=2),
            total_tokens=17,
        ),
    )
    if case == "length":
        finish.update(
            status="incomplete", incomplete_details=dict(reason="max_output_tokens")
        )
    items = [
        dict(
            type="function_call",
            id="item" + k,
            call_id=k,
            name="read",
            arguments=dump(v),
        )
        for k, v in tools
    ]
    if not stream:
        msg = dict(type="message", content=[dict(type="output_text", text=text)])
        return dict(finish, output=items or [msg])
    frames = []
    for i, item in enumerate(items):
        raw = item.pop("arguments")
        frames.append(
            dict(type="response.output_item.added", output_index=i, item=item)
        )
        for part in (raw[:5], raw[5:]):
            frames.append(
                dict(
                    type="response.function_call_arguments.delta",
                    output_index=i,
                    item_id=item["id"],
                    delta=part,
                )
            )
        frames.append(
            dict(
                type="response.function_call_arguments.done",
                output_index=i,
                item_id=item["id"],
                arguments=raw,
            )
        )
    if not items:
        frames.append(dict(type="response.output_text.delta", delta=text))
    return [*frames, dict(type="response." + finish["status"], response=finish)]


def messages(case, tools, stream):
    usage = dict(
        input_tokens=8, cache_read_input_tokens=4, cache_creation_input_tokens=1
    )
    reason = {"text": "end_turn", "length": "max_tokens"}.get(case, "tool_use")
    items = [dict(type="tool_use", id=k, name="read", input=v) for k, v in tools] or [
        dict(type="text", text=text)
    ]
    if not stream:
        return dict(
            content=items, stop_reason=reason, usage=dict(usage, output_tokens=5)
        )
    frames = [dict(type="message_start", message=dict(usage=usage))]
    for i, item in enumerate(items):
        block = item if not tools else dict(item, input={})
        frames.append(dict(type="content_block_start", index=i, content_block=block))
        if tools:
            raw = dump(item["input"])
            for part in (raw[:5], raw[5:]):
                frames.append(
                    dict(
                        type="content_block_delta",
                        index=i,
                        delta=dict(type="input_json_delta", partial_json=part),
                    )
                )
        frames.append(dict(type="content_block_stop", index=i))
    return [
        *frames,
        dict(
            type="message_delta",
            delta=dict(stop_reason=reason),
            usage=dict(output_tokens=5),
        ),
        dict(type="message_stop"),
    ]


def body(path, case, stream):
    tools = (
        []
        if case == "text"
        else [
            ("a", dict(file="说明.md")),
            ("b", dict(file=7 if case == "wrong" else "Cargo.toml")),
        ]
    )
    if case == "tool":
        a, b = ("流式.md", "GUIDE.md") if stream else ("完整.md", "Cargo.lock")
        tools = [("a", dict(file=a)), ("b", dict(file=b))]
    obj = {"chat/completions": chat, "responses": responses, "v1/messages": messages}[
        path
    ](case, tools, stream)
    if not stream:
        return dump(obj).encode()
    if case in cuts:
        obj.pop()
    return "".join(
        "data: " + (v if v == "[DONE]" else dump(v)) + "\r\n\r\n" for v in obj
    ).encode()


def response(prefix, path, case, stream):
    payload = body(path, case, stream)
    broken = case == "broken"
    mime = "text/event-stream" if stream else "application/json"
    head = f"HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nConnection: close\r\n"
    if prefix == "one":
        return (
            head + f"Content-Length: {len(payload) + int(broken)}\r\n\r\n"
        ).encode() + payload
    # 第一个中文字符从第一个字节后断开。
    mid = next(i for i, b in enumerate(payload) if b > 127) + 1
    chunks = [payload[:mid], payload[mid:]]
    coded = b"".join(f"{len(c):x}\r\n".encode() + c + b"\r\n" for c in chunks)
    return (
        (head + "Transfer-Encoding: chunked\r\n\r\n").encode()
        + coded
        + (b"" if broken else b"0\r\n\r\n")
    )

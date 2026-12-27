use super::*;

fn call(args: &str) -> Value {
    json!({"type":"function_call","id":"item","call_id":"c","name":"read","arguments":args})
}
fn add() -> Value {
    json!({"type":"response.output_item.added","output_index":0,"item":call("")})
}
fn delta() -> Value {
    json!({"type":"response.function_call_arguments.delta","output_index":0,"item_id":"item","delta":r#"{"n":1}"#})
}
fn end() -> Value {
    json!({"type":"response.completed","response":{"status":"completed"}})
}
async fn wire(frames: Vec<Value>) -> Result<Reply, CallError> {
    read_wire(Responses, frames, false).await
}

#[tokio::test]
async fn wrong_event_cannot_confirm_a_call() {
    let mut wrong = end();
    wrong["type"] = json!("response.incomplete");
    assert_eq!(wire(vec![add(), delta(), wrong]).await, Err(Invalid));
}

#[tokio::test]
async fn embedded_error_cannot_confirm_a_call() {
    let mut wrong = end();
    wrong["response"]["error"] = json!({"code":"failed"});
    assert_eq!(wire(vec![add(), delta(), wrong]).await, Err(Invalid));
}

#[tokio::test]
async fn wrong_item_cannot_supply_arguments() {
    let mut wrong = delta();
    wrong["item_id"] = json!("someone-else");
    assert_eq!(wire(vec![add(), wrong, end()]).await, Err(Invalid));
}

#[tokio::test]
async fn conflicting_output_cannot_confirm_an_earlier_proposal() {
    let mut wrong = end();
    wrong["response"]["output"] = json!([call(r#"{"n":2}"#)]);
    assert_eq!(wire(vec![add(), delta(), wrong]).await, Err(Invalid));
}

#[tokio::test]
async fn completion_only_output_is_not_lost() {
    let mut response = end();
    response["response"]["output"] =
        json!([{"type":"message","content":[{"type":"output_text","text":"ready"}]}]);
    assert_eq!(wire(vec![response]).await.unwrap().text, "ready");
}

fn snapshot(items: Vec<Value>) -> Value {
    json!({"type":"response.completed","response":{"status":"completed","output":items}})
}

fn done(item: Value) -> Value {
    json!({"type":"response.output_item.done","output_index":0,"item":item})
}
fn arguments_done() -> Value {
    json!({"type":"response.function_call_arguments.done","output_index":0,"item_id":"item","arguments":r#"{"n":1}"#})
}
fn msg(body: &str) -> Value {
    json!({"type":"message","id":"m","content":[{"type":"output_text","text":body}]})
}

#[tokio::test]
async fn equivalent_receipts_do_not_duplicate_arguments_or_calls() {
    let item = call(r#"{"n":1}"#);
    for frames in [
        vec![
            add(),
            delta(),
            arguments_done(),
            done(item.clone()),
            snapshot(vec![item.clone()]),
        ],
        vec![add(), arguments_done(), end()],
        vec![add(), done(item.clone()), end()],
        vec![snapshot(vec![item])],
        vec![add(), delta(), end()],
    ] {
        let r = wire(frames).await.unwrap();
        assert_eq!(r.stop, Stop::ToolUse);
        assert_eq!(r.calls.len(), 1);
        assert_eq!(r.calls[0].arguments, json!({"n":1}));
    }
}

#[tokio::test]
async fn stale_or_conflicting_tool_receipts_fail_closed() {
    let item = call(r#"{"n":1}"#);
    for (key, bad) in [
        ("id", "other"),
        ("name", "write"),
        ("call_id", "other"),
        ("status", "failed"),
        ("type", "message"),
    ] {
        let mut changed = item.clone();
        changed[key] = json!(bad);
        assert_eq!(
            wire(vec![add(), delta(), done(changed), end()]).await,
            Err(Invalid),
            "{key}"
        );
    }
    for frames in [
        vec![add(), arguments_done(), arguments_done(), end()],
        vec![add(), arguments_done(), delta(), end()],
        vec![add(), done(item.clone()), delta(), end()],
        vec![add(), delta(), snapshot(vec![])],
        vec![add(), delta(), snapshot(vec![msg("other")])],
        vec![
            add(),
            delta(),
            snapshot(vec![
                item.clone(),
                json!({"type":"function_call","id":"b","name":"read","call_id":"xx","arguments":r#"{"n":2}"#}),
            ]),
        ],
        vec![add(), delta(), done(item.clone()), done(item), end()],
        vec![delta(), add(), end()],
    ] {
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

#[tokio::test]
async fn incomplete_keeps_usage_but_never_delivers_calls() {
    let mut frame = json!({"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},"usage":{"input_tokens":80,"input_tokens_details":{"cached_tokens":20},"output_tokens":17}}});
    let r = wire(vec![add(), delta(), frame.clone()]).await.unwrap();
    assert_eq!((r.stop, r.calls.len()), (Stop::Length, 0));
    assert_eq!(
        (r.usage.input, r.usage.cache_read, r.usage.output),
        (Some(60), Some(20), Some(17))
    );
    frame["response"]["incomplete_details"]["reason"] = json!("unknown");
    assert_eq!(wire(vec![frame]).await, Err(Invalid));
}

#[tokio::test]
async fn reverse_ids_do_not_change_index_order() {
    let mut frames = vec![];
    for (i, id) in [(7, "a"), (2, "z")] {
        frames.push(json!({"type":"response.output_item.added","output_index":i,
            "item":{"type":"function_call","id":format!("item_{id}"),"name":"read","call_id":id}}));
    }
    for (i, id) in [(2, "z"), (7, "a")] {
        frames.push(json!({"type":"response.function_call_arguments.delta","output_index":i,"item_id":format!("item_{id}"),"delta":json!({"n":i}).to_string()}));
    }
    frames.push(end());
    let r = wire(frames).await.unwrap();
    assert_eq!(
        r.calls
            .iter()
            .map(|c| (c.id.as_str(), c.arguments["n"].as_u64()))
            .collect::<Vec<_>>(),
        [("z", Some(2)), ("a", Some(7))]
    );
}

#[tokio::test]
async fn escape_equivalent_keys_across_events_are_not_confirmed() {
    let mut frames = vec![add()];
    for part in [r#"{"n":1,"\u00"#, r#"6e":2}"#] {
        let mut frame = delta();
        frame["delta"] = json!(part);
        frames.push(frame);
    }
    frames.push(end());
    assert_eq!(wire(frames).await, Err(Invalid));
}

#[tokio::test]
async fn indexed_text_snapshots_and_done_do_not_duplicate() {
    let parts = vec![
        json!({"type":"response.output_item.added","output_index":0,"item":{"type":"message","id":"m","content":[]}}),
        json!({"type":"response.content_part.added","output_index":0,"content_index":0,"item_id":"m","part":{"type":"output_text","text":""}}),
        json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"item_id":"m","delta":"yes"}),
        json!({"type":"response.output_text.done","output_index":0,"content_index":0,"item_id":"m","text":"yes"}),
        json!({"type":"response.content_part.done","output_index":0,"content_index":0,"item_id":"m","part":{"type":"output_text","text":"yes"}}),
        done(msg("yes")),
        snapshot(vec![msg("yes")]),
    ];
    assert_eq!(wire(parts.clone()).await.unwrap().text, "yes");
    for (n, pointer) in [
        (3, "/text"),
        (4, "/part/text"),
        (5, "/item/content/0/text"),
        (6, "/response/output/0/content/0/text"),
    ] {
        let mut bad = parts.clone();
        *bad[n].pointer_mut(pointer).unwrap() = json!("no");
        assert_eq!(wire(bad).await, Err(Invalid));
    }
}

#[tokio::test]
async fn inconsistent_identity_refusal_or_incomplete_output_fails() {
    let mut other = end();
    other["response"]["id"] = json!("other");
    let mut incomplete = call(r#"{"n":1}"#);
    incomplete["status"] = json!("incomplete");
    let mut second = add();
    second["output_index"] = json!(1);
    second["item"]["call_id"] = json!("b");
    for frames in [
        vec![
            json!({"type":"response.created","response":{"id":"r"}}),
            other,
        ],
        vec![json!({"type":"response.refusal.done"}), end()],
        vec![add(), delta(), done(incomplete), end()],
        vec![add(), delta(), second, end()],
        vec![
            json!({"type":"response.output_text.delta","delta":"x"}),
            snapshot(vec![msg("y")]),
        ],
        vec![
            json!({"type":"response.output_text.delta","output_index":1,"delta":"x"}),
            json!({"type":"response.output_text.delta","output_index":0,"delta":"y"}),
            end(),
        ],
    ] {
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

#[tokio::test]
async fn unknown_output_is_not_harmless_metadata() {
    assert_eq!(
        wire(vec![
            json!({"type":"response.unknown.delta","delta":"x"}),
            end()
        ])
        .await,
        Err(Invalid)
    );
    assert_eq!(
        wire(vec![
            json!({"type":"ping"}),
            json!({"type":"response.output_text.delta","delta":"x"}),
            snapshot(vec![msg("x")])
        ])
        .await
        .unwrap()
        .text,
        "x"
    );
}

#[tokio::test]
async fn progress_refusal_cannot_be_ignored() {
    let progress = json!({"type":"response.in_progress","response":{"output":[{"type":"message","content":[{"type":"refusal","refusal":"no"}]}]}});
    assert_eq!(
        wire(vec![progress, add(), delta(), end()]).await,
        Err(Invalid)
    );
}

#[tokio::test]
async fn progress_is_metadata_only() {
    for kind in [
        "response.created",
        "response.in_progress",
        "response.queued",
    ] {
        for output in [
            json!([call(r#"{"n":2}"#)]),
            json!({}),
            json!("data"),
            Value::Null,
        ] {
            let progress = json!({"type":kind,"response":{"output":output}});
            assert_eq!(
                wire(vec![progress, add(), delta(), end()]).await,
                Err(Invalid)
            );
        }
        let empty = json!({"type":kind,"response":{"output":[]}});
        assert_eq!(
            wire(vec![empty, add(), delta(), end()]).await.unwrap().stop,
            Stop::ToolUse
        );
    }
}
#[tokio::test]
async fn start_cannot_claim_completion() {
    let mut closed = add();
    closed["item"]["status"] = json!("completed");
    assert_eq!(wire(vec![closed, delta(), end()]).await, Err(Invalid));
}
#[tokio::test]
async fn content_part_cannot_be_started_twice() {
    let part = json!({"type":"response.content_part.added","output_index":0,"content_index":0,"part":{"type":"output_text","text":"x"}});
    assert_eq!(wire(vec![part.clone(), part, end()]).await, Err(Invalid));
}
#[tokio::test]
async fn inconsistent_metadata_is_never_a_success() {
    let mut foreign = msg("untrusted");
    foreign["role"] = json!("user");
    let mut bad = delta();
    bad["response"] = json!({"error":{"message":"no"}});
    for frames in [
        vec![add(), bad, end()],
        vec![snapshot(vec![foreign])],
        vec![
            json!({"type":"response.created","response":{"refusal":"blocked"}}),
            end(),
        ],
    ] {
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

async fn full(payload: Value) -> Result<Reply, CallError> {
    let m = model(Responses);
    let (a, peer) = server(&m, "200 OK", payload.to_string());
    let mut ctx = Context::user("read");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "check".into(),
        parameters: json!({"type":"object","required":["n"]}),
    });
    let answer = complete(&m, ctx, CallOptions::with_adapter(a)).await;
    peer.join().unwrap();
    answer
}

#[tokio::test]
async fn error_or_refusal_on_a_block_always_wins() {
    for field in ["refusal", "error"] {
        let mut rejected = msg("ok");
        rejected["content"][0][field] = json!("no");
        let receipt = snapshot(vec![rejected.clone(), call(r#"{"n":1}"#)]);
        assert_eq!(full(receipt["response"].clone()).await, Err(Invalid));
        assert_eq!(wire(vec![receipt]).await, Err(Invalid));
        for kind in ["response.content_part.added", "response.content_part.done"] {
            let frame = json!({"type":kind,"output_index":0,"part":rejected["content"][0]});
            assert_eq!(wire(vec![frame, end()]).await, Err(Invalid));
        }
    }
}
fn limited(items: Vec<Value>) -> Value {
    json!({"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},"output":items}})
}
#[tokio::test]
async fn an_item_cannot_change_its_terminal_status() {
    let mut completed = call(r#"{"n":1}"#);
    completed["status"] = json!("completed");
    let mut short = completed.clone();
    short["status"] = json!("incomplete");
    for (first, last) in [
        (completed.clone(), short.clone()),
        (short, completed.clone()),
    ] {
        assert_eq!(
            wire(vec![add(), delta(), done(first), limited(vec![last])]).await,
            Err(Invalid)
        );
    }
    let mut other = msg("partial");
    other["status"] = json!("incomplete");
    let reply = wire(vec![
        add(),
        delta(),
        done(completed.clone()),
        limited(vec![completed, other]),
    ])
    .await
    .unwrap();
    assert_eq!(reply.stop, Stop::Length);
    assert!(reply.calls.is_empty());
    assert_eq!(reply.text, "partial");
}

#[tokio::test]
async fn misplaced_output_cannot_hide_a_refusal() {
    for field in ["content", "summary"] {
        let mut bad = call(r#"{"n":1}"#);
        bad[field] = json!([{"type":"output_text","text":"yes","refusal":"no"}]);
        for receipt in [snapshot(vec![bad.clone()]), limited(vec![bad.clone()])] {
            assert_eq!(full(receipt["response"].clone()).await, Err(Invalid));
            assert_eq!(wire(vec![receipt]).await, Err(Invalid));
        }
        assert_eq!(
            wire(vec![add(), delta(), done(bad), end()]).await,
            Err(Invalid)
        );
    }
}

#[tokio::test]
async fn compact_channel_cannot_be_bound_twice() {
    let mut last = done(msg("b"));
    last["output_index"] = json!(1);
    last["item"]["id"] = json!("second");
    let text = |s: &str| json!({"type":"response.output_text.delta","delta":s});
    assert_eq!(
        wire(vec![text("a"), done(msg("a")), text("b"), last, end()]).await,
        Err(Invalid)
    );
    assert_eq!(
        wire(vec![text("a"), done(msg("a")), end()])
            .await
            .unwrap()
            .text,
        "a"
    );
}

#[tokio::test]
async fn reject_unexpected_output_at_all_envelope_levels() {
    let bad = json!([{"type":"refusal","refusal":"no"}]);
    let base = snapshot(vec![msg("x"), call(r#"{"n":1}"#)]);
    for (where_, field) in [
        ("", "content"),
        ("/response", "summary"),
        ("/response/output/0", "summary"),
        ("/response/output/0/content/0", "output"),
    ] {
        let mut receipt = base.clone();
        receipt.pointer_mut(where_).unwrap()[field] = bad.clone();
        assert_eq!(wire(vec![receipt]).await, Err(Invalid));
    }
}

#[tokio::test]
async fn compact_content_requires_a_unique_matching_receipt_when_slots_exist() {
    for (channel, kind, field, block) in [
        ("output_text", "message", "content", "output_text"),
        (
            "reasoning_summary_text",
            "reasoning",
            "summary",
            "summary_text",
        ),
        ("reasoning_text", "reasoning", "content", "reasoning_text"),
    ] {
        let start = |i: u32| json!({"type":"response.output_item.added","output_index":i,"item":{"type":kind,"id":format!("m{i}"),field:[]}});
        let text = json!({"type":format!("response.{channel}.delta"),"delta":"x"});
        let empty = json!({"type":kind,"id":"m0",field:[]});
        let valid = json!({"type":kind,"id":"m0",field:[{"type":block,"text":"x"}]});
        for frames in [
            vec![start(0), start(1), text.clone(), end()],
            vec![start(0), text.clone(), done(empty.clone()), end()],
            vec![done(empty), text.clone(), end()],
            vec![start(0), text.clone(), end()],
            vec![start(0), start(1), text.clone(), done(valid.clone()), end()],
        ] {
            assert_eq!(wire(frames).await, Err(Invalid), "{channel}");
        }
        for frames in [
            vec![text.clone(), end()],
            vec![start(0), text.clone(), done(valid.clone()), end()],
            vec![text, snapshot(vec![valid])],
        ] {
            let r = wire(frames).await.unwrap();
            assert_eq!(
                if kind == "message" {
                    r.text
                } else {
                    r.reasoning
                },
                "x"
            );
        }
    }
}

#[tokio::test]
async fn late_empty_slot_cannot_hide_behind_missing_output_on_truncation() {
    let text = json!({"type":"response.output_text.delta","delta":"x"});
    let late = json!({"type":"response.output_item.added","output_index":1,"item":{"type":"message","id":"late","content":[]}});
    let short = json!({"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"}}});
    assert_eq!(
        wire(vec![text.clone(), done(msg("x")), late, short.clone()]).await,
        Err(Invalid)
    );
    let valid = wire(vec![text, done(msg("x")), short]).await.unwrap();
    assert_eq!((valid.stop, valid.text.as_str()), (Stop::Length, "x"));
}

#[tokio::test]
async fn full_and_streamed_tool_results_agree_even_with_business_keys_named_like_errors() {
    let args = r#"{"n":1,"refusal":"business","error":true,"content":["ok"]}"#;
    let receipt = snapshot(vec![call(args)]);
    let mut fragment = delta();
    fragment["delta"] = json!(args);
    let from_stream = wire(vec![add(), fragment, done(call(args)), receipt.clone()])
        .await
        .unwrap();
    let complete = full(receipt["response"].clone()).await.unwrap();
    assert_eq!(from_stream, complete);
    assert_eq!(complete.calls[0].arguments["refusal"], "business");
}

#[tokio::test]
async fn failed_or_incomplete_full_responses_cannot_produce_tools() {
    let mut bad = snapshot(vec![call(r#"{"n":1}"#)])["response"].clone();
    bad["error"] = json!({"message":"bad"});
    assert_eq!(full(bad).await, Err(Invalid));
    let short = limited(vec![call("{")]);
    let r = full(short["response"].clone()).await.unwrap();
    assert_eq!(r.stop, Stop::Length);
    assert!(r.calls.is_empty());
}
#[tokio::test]
async fn unindexed_reasoning_and_summary_use_arrival_order() {
    let reasoning = |s: &str| json!({"type":"response.reasoning_text.delta","delta":s});
    let summary = json!({"type":"response.reasoning_summary_text.delta","delta":"S"});
    let short = json!({"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"},"usage":{"output_tokens":5}}});
    for (terminal, stop) in [(end(), Stop::Complete), (short, Stop::Length)] {
        for interleaved in [false, true] {
            let mut frames = vec![reasoning("P"), summary.clone()];
            if interleaved {
                frames.push(reasoning("Q"));
            }
            frames.push(json!({"type":"response.output_text.delta","delta":"answer"}));
            frames.push(terminal.clone());
            let result = wire(frames).await.unwrap();
            assert_eq!(result.reasoning, if interleaved { "PSQ" } else { "PS" });
            assert_eq!(result.text, "answer");
            assert_eq!(result.stop, stop);
            if stop == Stop::Length {
                assert_eq!(result.usage.output, Some(5));
            }
        }
    }
    let item = json!({"type":"reasoning","summary":[{"type":"summary_text","text":"S"}],
        "content":[{"type":"reasoning_text","text":"P"}]});
    assert_eq!(
        wire(vec![reasoning("P"), summary, snapshot(vec![item])]).await,
        Err(Invalid)
    );
}
#[tokio::test]
async fn done_only_tool_is_delivered_once_and_receipt_whitespace_is_significant() {
    let reply = wire(vec![done(call(r#"{"n":1}"#)), end()]).await.unwrap();
    assert_eq!(reply.calls.len(), 1);
    assert_eq!(reply.calls[0].arguments, json!({"n":1}));
    assert_eq!(
        wire(vec![add(), delta(), done(call(r#"{"n": 1}"#)), end()]).await,
        Err(Invalid)
    );
}

#[tokio::test]
async fn matching_compact_channels_bind_once_despite_progress_changes() {
    let item = json!({"type":"reasoning","summary":[{"type":"summary_text","text":"S"}],
        "content":[{"type":"reasoning_text","text":"P"}]});
    let r = wire(vec![
        json!({"type":"response.queued","response":{"status":"in_progress","id":"r","output":[]}}),
        json!({"type":"response.in_progress","response":{"status":"queued","id":"r"}}),
        json!({"type":"response.reasoning_summary_text.delta","delta":"S"}),
        json!({"type":"response.reasoning_text.delta","delta":"P"}),
        done(item.clone()),
        snapshot(vec![item]),
    ])
    .await
    .unwrap();
    assert_eq!(r.reasoning, "SP");
    assert_eq!(r.stop, Stop::Complete);
}

#[tokio::test]
async fn progress_incomplete_details_at_either_level_stop_before_publication() {
    for event in [
        "response.created",
        "response.in_progress",
        "response.queued",
    ] {
        let base = json!({"type":event,"incomplete_details":null,"response":{"incomplete_details":null,"status":"in_progress"}});
        assert_eq!(
            wire(vec![base.clone(), add(), delta(), end()])
                .await
                .unwrap()
                .stop,
            Stop::ToolUse
        );
        for level in ["", "/response"] {
            let mut bad = base.clone();
            bad.pointer_mut(level).unwrap()["incomplete_details"] =
                json!({"reason":"content_filter"});
            let m = model(Responses);
            let data = [bad, add(), delta(), end()]
                .iter()
                .map(|v| format!("data: {v}\n\n"))
                .collect();
            let (a, peer) = server(&m, "200 OK", data);
            let mut ctx = Context::user("check");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "read".into(),
                parameters: json!({"type":"object"}),
            });
            let mut r = stream(&m, ctx, CallOptions::with_adapter(a)).await.unwrap();
            let exposed = r.next().await.is_some();
            let result = r.finish().await;
            peer.join().unwrap();
            assert_eq!((exposed, result), (false, Err(Invalid)), "{event} {level}");
        }
    }
}
#[tokio::test]
async fn closed_empty_text_cannot_be_extended_or_replaced() {
    let empty = msg("");
    let mut extended = empty.clone();
    extended["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"output_text","text":""}));
    for changed in [extended, msg("new")] {
        assert_eq!(
            wire(vec![done(empty.clone()), snapshot(vec![changed])]).await,
            Err(Invalid)
        );
    }
}

#[tokio::test]
async fn progress_and_annotations_cannot_commit_output() {
    let progress =
        json!({"type":"response.queued","response":{"id":"r","status":"queued","output":[]}});
    let note = json!({"type":"response.output_text.annotation.added","response_id":"r"});
    let text = json!({"type":"response.output_text.delta","response_id":"r","delta":"hi"});
    let legal = vec![progress.clone(), text.clone(), note.clone(), end()];
    assert_eq!(wire(legal).await.unwrap().text, "hi");
    for misplaced in [
        json!({"type":"response.queued","response":{"output":[{}]}}),
        json!({"type":"response.output_text.annotation.added","item":call("{}")}),
        json!({"type":"response.output_text.delta","delta":"more","status":"completed"}),
        json!({"type":"response.in_progress","response":{"id":"other"}}),
        json!({"type":"response.other"}),
    ] {
        let frames = vec![progress.clone(), text.clone(), misplaced, end()];
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

#[tokio::test]
async fn repeated_outer_item_id_must_agree_with_nested_id() {
    for id in ["item", "other"] {
        let mut added = add();
        added["item_id"] = json!(id);
        // Later frames independently agree with the outer id. Only the
        // contradictory identity in the original frame should fail the call.
        let mut args = delta();
        args["item_id"] = json!(id);
        let reply = wire(vec![added, args, end()]).await;
        if id == "item" {
            let ok = reply.unwrap();
            assert_eq!(ok.stop, Stop::ToolUse);
            assert_eq!(ok.calls.len(), 1);
            assert_eq!(ok.calls[0].arguments, json!({"n":1}));
        } else {
            assert_eq!(reply, Err(Invalid));
        }
    }
}

fn annotation() -> Value {
    json!({"type":"response.output_text.annotation.added","item_id":"m","output_index":0,
       "content_index":0,"annotation_index":2,"annotation":{"type":"file_citation","index":0}})
}

#[tokio::test]
async fn annotation_cannot_redirect_or_create_a_text_slot() {
    let text = json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"item_id":"m","delta":"yes"});
    let note = annotation();
    let expected = wire(vec![text.clone(), end()]).await.unwrap();
    assert_eq!(
        wire(vec![text.clone(), note.clone(), end()]).await,
        Ok(expected)
    );
    for (key, value) in [
        ("item_id", json!("other")),
        ("item_id", json!({})),
        ("item_id", json!("")),
        ("output_index", json!(1)),
        ("output_index", json!(-1)),
        ("annotation_index", json!(4294967296u64)),
        ("content_index", json!(1)),
        ("content_index", json!("0")),
        ("text", json!("extra")),
        ("delta", json!("extra")),
    ] {
        let mut conflict = note.clone();
        conflict[key] = value;
        assert_eq!(
            wire(vec![text.clone(), conflict, end()]).await,
            Err(Invalid),
            "{key}"
        );
    }
    assert_eq!(wire(vec![note, text, end()]).await, Err(Invalid));
}

#[tokio::test]
async fn annotation_cannot_identify_a_tool_as_text() {
    for id in ["item", "other"] {
        let mut note = annotation();
        note["item_id"] = json!(id);
        assert_eq!(wire(vec![add(), note, delta(), end()]).await, Err(Invalid));
    }
}

#[tokio::test]
async fn annotation_indices_are_optional_but_never_null() {
    let text =
        json!({"type":"response.output_text.done","output_index":0,"item_id":"m","text":"ok"});
    let note = json!({"type":"response.output_text.annotation.added","output_index":0,
        "item_id":"m","annotation":{"delta":"opaque"},"sequence_number":"opaque"});
    let expected = wire(vec![text.clone(), end()]).await.unwrap();
    for number in [None, Some(0), Some(u32::MAX)] {
        let mut valid = note.clone();
        if let Some(n) = number {
            valid["annotation_index"] = json!(n);
        }
        let reply = wire(vec![text.clone(), valid.clone(), valid, end()])
            .await
            .unwrap();
        assert_eq!(reply, expected);
    }
    for key in [
        "item_id",
        "content_index",
        "output_index",
        "annotation_index",
    ] {
        let mut bad = note.clone();
        bad[key] = Value::Null;
        assert_eq!(
            wire(vec![text.clone(), bad, end()]).await,
            Err(Invalid),
            "{key}"
        );
    }
}

#[tokio::test]
async fn an_existing_id_at_another_output_cannot_annotate_this_text() {
    let first =
        json!({"type":"response.output_text.delta","output_index":0,"item_id":"m","delta":"A"});
    let second =
        json!({"type":"response.output_text.delta","output_index":1,"item_id":"n","delta":"B"});
    let mut frames = vec![first, second, annotation(), end()];
    assert_eq!(wire(frames.clone()).await.unwrap().text, "AB");
    frames[2]["item_id"] = json!("n");
    assert_eq!(wire(frames).await, Err(Invalid));
}

#[tokio::test]
async fn annotations_follow_compact_text_to_its_confirmed_slot() {
    let compact = json!({"type":"response.output_text.delta","delta":"A"});
    let plain = json!({"type":"response.output_text.annotation.added"});
    let confirm = done(msg("A"));
    let mut frames = vec![compact, plain.clone(), confirm, annotation(), end()];
    assert_eq!(wire(frames.clone()).await.unwrap().text, "A");
    frames[3] = plain;
    assert_eq!(wire(frames.clone()).await, Err(Invalid));
    frames[3] = annotation();
    frames[1] = annotation();
    assert_eq!(wire(frames).await, Err(Invalid));
}

#[tokio::test]
async fn annotations_require_prior_text_and_cannot_supply_an_item_id() {
    let text = json!({"type":"response.output_text.delta","output_index":0,"delta":"A"});
    let reasoning =
        json!({"type":"response.reasoning_text.delta","output_index":0,"item_id":"m","delta":"A"});
    let plain = json!({"type":"response.output_text.annotation.added","output_index":0});
    assert_eq!(
        wire(vec![text.clone(), plain, end()]).await.unwrap().text,
        "A"
    );
    for prior in [text, reasoning] {
        let mut frames = vec![prior, end()];
        assert!(wire(frames.clone()).await.is_ok());
        frames.insert(1, annotation());
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

#[tokio::test]
async fn control_frames_may_bind_the_response_but_cannot_change_it() {
    let text = json!({"type":"response.output_text.delta","delta":"A"});
    for tag in ["ping", "response.output_text.annotation.added"] {
        let control = json!({"type":tag,"response_id":"r"});
        let mut frames = vec![text.clone(), control, end()];
        frames[2]["response"]["id"] = json!("r");
        assert_eq!(wire(frames.clone()).await.unwrap().text, "A");
        frames[2]["response"]["id"] = json!("other");
        assert_eq!(wire(frames).await, Err(Invalid));
    }
}

#[tokio::test]
async fn first_identity_conflict_stops_before_the_next_preview() {
    // Only the embedded ID identifies the item on entry. Following frames never
    // restate that identity, so a late check cannot make this test pass.
    let suffix = json!({"type":"response.output_text.delta","delta":"later"});
    let started = Event::ToolStarted {
        index: 0,
        id: "c".into(),
        name: "read".into(),
    };
    let fragment = Event::ToolFragment {
        index: 0,
        arguments: r#"{"n":1}"#.into(),
    };
    let mut no_id_delta = delta();
    no_id_delta.as_object_mut().unwrap().remove("item_id");
    for (before, receipt, prior) in [
        (vec![add()], delta(), vec![started.clone()]),
        (
            vec![add(), no_id_delta.clone()],
            arguments_done(),
            vec![started.clone(), fragment.clone()],
        ),
        (
            vec![add(), no_id_delta],
            done(call(r#"{"n":1}"#)),
            vec![started.clone(), fragment.clone()],
        ),
    ] {
        let mut frames = before;
        let error_at = frames.len();
        frames.extend([receipt, suffix.clone(), end()]);
        let (events, ok) = observe(Responses, sse_data(&frames)).await;
        assert_eq!(
            events,
            [
                started.clone(),
                fragment.clone(),
                Event::Text("later".into())
            ]
        );
        assert_eq!(ok.unwrap().stop, Stop::ToolUse);
        let bad = &mut frames[error_at];
        if bad.get("item").is_some() {
            bad["item"]["id"] = json!("other");
        } else {
            bad["item_id"] = json!("other");
        }
        assert_eq!(
            observe(Responses, sse_data(&frames)).await,
            (prior, Err(Invalid))
        );
    }
}

#[tokio::test]
async fn only_supported_part_families_and_phases_may_publish_reasoning() {
    for (family, kind) in [
        ("content_part", "reasoning_text"),
        ("reasoning_summary_part", "summary_text"),
    ] {
        let mut part = json!({"type":format!("response.{family}.added"),"output_index":0,"part":{"type":kind,"text":"A"}});
        let mut close = part.clone();
        close["type"] = json!(format!("response.{family}.done"));
        let reply = wire(vec![part.clone(), close, end()]).await.unwrap();
        assert_eq!(reply.reasoning, "A");
        let mut wrong = part.clone();
        wrong["part"]["type"] = json!(if kind == "summary_text" {
            "reasoning_text"
        } else {
            "summary_text"
        });
        part["type"] = json!(format!("response.{family}.delta"));
        for first in [part, wrong] {
            assert_eq!(
                observe(Responses, sse_data(&[first, end()])).await,
                (vec![], Err(Invalid))
            );
        }
    }
    let mut unknown = add();
    unknown["type"] = json!("response.output_item.delta");
    assert_eq!(
        observe(Responses, sse_data(&[unknown, delta(), end()])).await,
        (vec![], Err(Invalid))
    );
}

#[tokio::test]
async fn an_outer_id_can_identify_an_item_without_an_embedded_id() {
    let mut outer = add();
    outer["item_id"] = json!("item");
    outer["item"].as_object_mut().unwrap().remove("id");
    let reply = wire(vec![outer.clone(), delta(), end()]).await.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    outer["item_id"] = json!("wrong");
    assert_eq!(wire(vec![outer, delta(), end()]).await, Err(Invalid));
}

#[tokio::test]
async fn arguments_done_rejects_an_embedded_item_after_tool_start() {
    let mut frames = [add(), arguments_done(), end()];
    let started = Event::ToolStarted {
        index: 0,
        id: "c".into(),
        name: "read".into(),
    };
    let (events, result) = observe(Responses, sse_data(&frames)).await;
    assert_eq!(
        events,
        [
            started.clone(),
            Event::ToolFragment {
                index: 0,
                arguments: r#"{"n":1}"#.into(),
            },
        ]
    );
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(
        reply.calls,
        [ToolCall {
            id: "c".into(),
            name: "read".into(),
            arguments: json!({"n":1}),
        }]
    );

    // The same tool is already open. Only the receipt's shape changes.
    frames[1]["item"] = frames[0]["item"].clone();
    assert_eq!(
        observe(Responses, sse_data(&frames)).await,
        (vec![started], Err(Invalid))
    );
}

#[tokio::test]
async fn a_snapshot_can_introduce_a_whole_batch_but_cannot_extend_one() {
    let mut second = call(r#"{"n":2}"#);
    second["id"] = json!("second");
    second["call_id"] = json!("b");
    let receipt = snapshot(vec![call(r#"{"n":1}"#), second]);
    let expected = [
        Event::ToolStarted {
            index: 0,
            id: "c".into(),
            name: "read".into(),
        },
        Event::ToolFragment {
            index: 0,
            arguments: r#"{"n":1}"#.into(),
        },
        Event::ToolStarted {
            index: 1,
            id: "b".into(),
            name: "read".into(),
        },
        Event::ToolFragment {
            index: 1,
            arguments: r#"{"n":2}"#.into(),
        },
    ];
    let (events, result) = observe(Responses, sse_data(std::slice::from_ref(&receipt))).await;
    assert_eq!(events, expected);
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(
        reply.calls,
        [
            ToolCall {
                id: "c".into(),
                name: "read".into(),
                arguments: json!({"n":1})
            },
            ToolCall {
                id: "b".into(),
                name: "read".into(),
                arguments: json!({"n":2})
            },
        ]
    );
    assert_eq!(full(receipt["response"].clone()).await.unwrap(), reply);

    // Only the initial state differs. The second call must not even start.
    assert_eq!(
        observe(Responses, sse_data(&[add(), delta(), receipt])).await,
        (expected[..2].to_vec(), Err(Invalid))
    );
}

#[tokio::test]
async fn snapshot_rejection_preserves_the_exact_prefix_and_withholds_usage() {
    let mut second = msg("B");
    second["id"] = json!("second");
    let mut receipt = snapshot(vec![msg("A"), second]);
    receipt["response"]["usage"] = json!({"output_tokens":9});
    let reply = wire(vec![receipt.clone()]).await.unwrap();
    assert_eq!(reply.text, "AB");
    assert_eq!(reply.usage.output, Some(9));
    receipt["response"]["output"][1]["status"] = json!("incomplete");
    assert_eq!(
        observe(Responses, sse_data(&[receipt])).await,
        (vec![Event::Text("A".into())], Err(Invalid))
    );
}

#[tokio::test]
async fn a_repeated_empty_start_cannot_publish_the_following_text() {
    let start = json!({"type":"response.output_item.added","output_index":0,
        "item":{"type":"message","id":"m","content":[]}});
    let text = json!({"type":"response.output_text.delta","output_index":0,"delta":"A"});
    let mut frames = vec![start.clone(), text, end()];
    assert_eq!(wire(frames.clone()).await.unwrap().text, "A");
    frames.insert(1, start);
    assert_eq!(
        observe(Responses, sse_data(&frames)).await,
        (vec![], Err(Invalid))
    );
}

#[tokio::test]
async fn indexed_and_compact_text_receipts_must_match_block_counts() {
    let compact = json!({"type":"response.output_text.delta","delta":"A"});
    let mut two = msg("A");
    two["content"]
        .as_array_mut()
        .unwrap()
        .push(json!({"type":"output_text","text":"B"}));
    let longer = snapshot(vec![two]);
    let shorter = snapshot(vec![msg("A")]);
    for first in [compact, done(msg("A"))] {
        assert_eq!(
            wire(vec![first.clone(), shorter.clone()])
                .await
                .unwrap()
                .text,
            "A"
        );
        assert_eq!(
            observe(Responses, sse_data(&[first, longer.clone()])).await,
            (vec![Event::Text("A".into())], Err(Invalid))
        );
    }
    let a =
        json!({"type":"response.output_text.delta","output_index":0,"content_index":0,"delta":"A"});
    let b =
        json!({"type":"response.output_text.delta","output_index":0,"content_index":1,"delta":"B"});
    assert_eq!(
        wire(vec![a.clone(), b.clone(), longer]).await.unwrap().text,
        "AB"
    );
    assert_eq!(
        observe(Responses, sse_data(&[a, b, shorter])).await,
        (
            vec![Event::Text("A".into()), Event::Text("B".into())],
            Err(Invalid)
        )
    );
}

#[tokio::test]
async fn an_empty_arguments_receipt_already_seals_the_call() {
    let mut frames = [
        add(),
        arguments_done(),
        done(call(r#"{"n":1}"#)),
        json!({"type":"response.output_text.delta","delta":"later"}),
        end(),
    ];
    let reply = wire(frames.to_vec()).await.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(reply.text, "later");
    frames[1]["arguments"] = json!("");
    assert_eq!(
        observe(Responses, sse_data(&frames)).await,
        (
            vec![Event::ToolStarted {
                index: 0,
                id: "c".into(),
                name: "read".into()
            }],
            Err(Invalid)
        )
    );
}

#[tokio::test]
async fn invalid_response_identity_cannot_confirm_a_text_preview() {
    let text = json!({"type":"response.output_text.delta","delta":"A"});
    for id in ["  ", "x\ny"] {
        let mut receipt = end();
        receipt["response"]["id"] = json!(id);
        assert_eq!(
            observe(Responses, sse_data(&[text.clone(), receipt])).await,
            (vec![Event::Text("A".into())], Err(Invalid))
        );
    }
    let mut receipt = end();
    receipt["response"]["id"] = json!("valid");
    assert_eq!(wire(vec![text, receipt]).await.unwrap().text, "A");
}

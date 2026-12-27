//! Progress may establish a response ID. An annotation may only refer to known text.
use super::*;
const ANNOTATION: &[&str] = &[
    "response_id",
    "item_id",
    "output_index",
    "content_index",
    "annotation_index",
    "annotation",
];

impl State {
    pub(super) fn annotation(&self, v: &Value) -> Result {
        control::envelope(v, ANNOTATION)?;
        let output = v.get("output_index").map(index).transpose()?;
        let part = v.get("content_index").map(index).transpose()?.unwrap_or(0);
        if let Some(number) = v.get("annotation_index") {
            index(number)?;
        }
        if !self.text.contains_key(&(output, Channel::Text, part)) {
            return Err(Invalid);
        }
        self.check_item(output, v.get("item_id"))
    }

    fn check_item(&self, output: Option<u32>, item: Option<&Value>) -> Result {
        if let Some(raw) = item {
            let id = string(raw)?;
            if output.is_none() || self.ids.get(id).copied() != output {
                return Err(Invalid);
            }
        }
        Ok(())
    }

    pub(super) fn progress(&mut self, v: &Value) -> Result {
        control::envelope(v, &["response_id", "response"])?;
        let body = &v["response"];
        shape(body, &["output"])?;
        settings(body)?;
        if body
            .get("output")
            .is_some_and(|out| !out.as_array().is_some_and(Vec::is_empty))
        {
            return Err(Invalid);
        }
        let status = &body["status"];
        if !status.is_null() && !matches!(status.as_str(), Some("queued" | "in_progress")) {
            return Err(Invalid);
        }
        bind(&mut self.response_id, &body["id"])
    }
}

fn settings(body: &Value) -> Result {
    fields(body, &["id", "input", "text", "usage"])?;
    for key in ["text", "reasoning"] {
        if !body[key].is_null() && !body[key].is_object() {
            return Err(Invalid);
        }
    }
    for key in ["output_text", "reasoning_text", "summary_text", "call_id"] {
        if !body[key].is_null() {
            return Err(Invalid);
        }
    }
    Ok(())
}

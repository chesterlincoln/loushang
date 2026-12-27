from pathlib import Path

def change(text, old, new, count=1):
    if text.count(old) != count:
        raise ValueError(old)
    return text.replace(old, new)

p = Path("sdk/src/ai/invoke/monitor.rs")
s = p.read_text()
s = change(s, "    pub stage: Stage,", "    pub stage: Stage,\n    pub worker_joined: bool,")
s = change(s, "            stage: Stage::Preparing,", "            stage: Stage::Preparing,\n            worker_joined: false,")
s = change(s, "        stage: Stage,", "        stage: Stage,\n        joined: bool,", 2)
s = change(s, "self.enqueue(monitor, tx, stage)", "self.enqueue(monitor, tx, stage, joined)")
s = change(s, "        state.stage = stage.clone();", "        state.stage = stage.clone();\n        state.worker_joined = joined;")
for arg in ["Stage::Sending", "stop.clone()", "Stage::Retry"]:
    s = change(s, "Some(&tx), " + arg + ")", "Some(&tx), " + arg + ", false)")
p.write_text(s)

p = Path("sdk/src/ai/invoke/runtime.rs")
s = p.read_text()
s = change(s, "self.trace.as_ref(), stage);", "self.trace.as_ref(), stage, false);")
s = change(s, "map_err(Clone::clone));", "map_err(Clone::clone), true);")
s = change(s, "fn notify(&mut self, result: Result<Stop, CallError>)", "fn notify(&mut self, result: Result<Stop, CallError>, joined: bool)")
s = change(s, "receipt.log(Stage::Finished(result.clone()));",
           "receipt.delivery.publish(&receipt.monitor, receipt.trace.as_ref(), Stage::Finished(result.clone()), joined);")
s = change(s, "self.notify(Err(CallError::Cancelled));", "self.notify(Err(CallError::Cancelled), false);")
p.write_text(s)

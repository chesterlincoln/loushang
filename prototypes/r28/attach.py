"""Only for the isolated SDK after changing to its client directory."""
from pathlib import Path

base = Path("../src/harness")
driver = base / "session/inputs/drive.rs"
runtime = base / "runtime.rs"


def edit(old, new):
    global text
    if text.count(old) != 1:
        raise ValueError(old)
    text = text.replace(old, new)


text = driver.read_text()
edit("    gate: Gate,", "    gate: Gate,\n    spent: bool,")
edit("Ok(Queued { session, gate })", "Ok(Queued { session, gate, spent: false })")
edit("        self.gate.change(&mut self.session, request)", """        if self.spent {return Err(Error::State);}
        self.gate.change(&mut self.session, request)""")
start = text.index("    pub async fn drive(")
end = text.index("        let mut run = Run", start)
signature = text[start:end]
trial = signature.replace("mut self,", "&mut self,")
args = "product, ui, approval_timeout, turn"
tail = "collect, authorize).await\n    }\n"
wrapper = signature.replace("mut collect:", "collect:").replace("mut authorize:", "authorize:")
policy = "&mut dyn crate::harness::governance::Recording"
reason = '    #[expect(clippy::too_many_arguments, reason="same explicit controls as Queued::drive plus the recording policy")]\n'
edit(signature,
     wrapper + "        self.drive_inner(" + args + ", None, " + tail +
     reason + wrapper.replace("mut self,", "&mut self,").replace("fn drive(", "fn drive_recorded(")
     .replace("turn: Turn,", "turn: Turn, recording: " + policy + ",") +
     "        self.drive_inner(" + args + ", Some(recording), " + tail +
     reason + trial.replace("pub async fn drive(", "async fn drive_inner(")
     .replace("turn: Turn,", "turn: Turn, recording: Option<" + policy + ">,") +
     """        if std::mem::replace(&mut self.spent, true) ||
            (recording.is_some() && turn.options.recorder.is_some()) {
            return Err(Failure::Policy);
        }
""")
edit("turn, None, Some(delivery)", "turn, recording, Some(delivery)")
driver.write_text(text)

text = runtime.read_text()
edit("    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure>;",
"""    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure>;
    fn bind_after_reply(&mut self, _site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        Err(Failure::Policy)
    }""")
edit("    pending: Option<String>,","    pending: Option<String>,\n    after_reply: bool,")
edit("                pending: None,","                pending: None,\n                after_reply: false,")
edit("        let bound = recorded.policy.bind(Sampling {","        let site = Sampling {")
edit("""        })?;
        self.run.check_writer()?;
        recorded.pending""","""        };
        let bound = if recorded.after_reply {
            recorded.policy.bind_after_reply(site)?
        } else {
            recorded.policy.bind(site)?
        };
        self.run.check_writer()?;
        recorded.pending""")
edit("            self.run.append_at(&op, action)?;", """            self.run.append_at(&op, action)?;
            recorded.after_reply = reply.calls.is_empty();""")
runtime.write_text(text)

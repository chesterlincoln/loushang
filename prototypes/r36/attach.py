"""Apply the trial to the isolated Hosting consumer only."""
from pathlib import Path

path = Path("sdk/src/hosting/workspace/write.rs")
text = path.read_text()


def change(old, new):
    global text
    if text.count(old) != 1:
        raise ValueError(old)
    text = text.replace(old, new)


change("    mode: u32,", "    approved: Metadata,\n    original: String,")
change("let mut mode = None;", "let mut approved = None;")
change("let snapshot = self.capture", "let mut snapshot = self.capture")
change("mode = Some(input.1.mode() & 0o777);", "approved = Some(input.1.clone());")
change("let mode = mode.ok_or", "let approved = approved.ok_or")
change("snapshot.inputs.get(path)", "snapshot.inputs.remove(path)")
change("Sha256::digest(original)", "Sha256::digest(&original)")
change("            mode,", "            approved,\n            original,")
change("replacement.prepare(inputs.mode,", "replacement.prepare(inputs.approved.mode() & 0o777,")
change("impl Workspace {", """impl LockedInputs {
    fn matches(&self, now: &Metadata) -> bool {
        let fields = |m: &Metadata| (m.dev(), m.ino(), m.mode(), m.ctime(), m.ctime_nsec());
        fields(&self.approved) == fields(now)
    }
}

impl Workspace {
    fn recheck_target(&self, inputs: &LockedInputs, path: &str, dir: &File) -> Result<(), Error> {
        let (text, meta) = Self::read_input(&self.open_input(path)?)?;
        if text != inputs.original || !inputs.matches(&meta) {
            return Err(Error::Conflict);
        }
        self.verify_parent(path, dir)?;
        if !inputs.matches(&Self::input_meta(&self.open_input(path)?)?) {
            return Err(Error::Conflict);
        }
        Ok(())
    }
""")
change("        let publishing = replacement.publish", """        self.recheck_target(inputs, path, &dir)?;
        running(cancel)?;
        let publishing = replacement.publish""")
path.write_text(text)

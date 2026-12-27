"""Attach the scripted backend only to check.sh's temporary Hosting SDK."""
import pathlib
import shutil
import sys

source = pathlib.Path(__file__).resolve().parent
sdk = pathlib.Path(sys.argv[1]).resolve()
if (sdk.parts[-3:] != ("sdk", "src", "hosting")
        or not sdk.parents[2].name.startswith("proof.")
        or 'name = "proof"' not in (sdk.parents[2] / "Cargo.toml").read_text().splitlines()):
    sys.exit("not the isolated proof workspace")


def patch(name, changes):
    path = sdk / name
    data = path.read_text()
    for old, new in changes:
        if data.count(old) != 1:
            sys.exit(f"unexpected SDK text: {name} {old}")
        data = data.replace(old, new)
    path.write_text(data)


for file in ("fake.rs", "receipt.rs"):
    shutil.copyfile(source / file, sdk / file)
shutil.copytree(source / "fake", sdk / "fake")
patch("mod.rs", [
    ("mod isolation;", "mod fake;\nuse fake as isolation;\nmod receipt;\npub use receipt::*;"),
])
patch("workspace.rs", [
    ("Pending::start(command,", "Pending::start(plan, command,"),
    ("        check::collect(&mut self.pending, check).await", """        self.finish_check_receipt(check).await?.legacy()
    }

    /// Collect once. A detailed receipt can still have outcome Unknown.
    pub async fn finish_check_receipt(&mut self, check: &Check) -> Result<CheckReceipt, Error> {
        check::collect(&mut self.pending, check).await"""),
])

# Only the SDK library is built. Exclude its backend-specific unit tests.
check = sdk / "check.rs"
body, marker, _ = check.read_text().partition("#[cfg(test)]\nmod tests {")
if not marker:
    sys.exit("missing check module boundary")
check.write_text(body)
patch("check.rs", [
    ("oneshot::Receiver<Result<Effect, Error>>", "oneshot::Receiver<Result<CheckReceipt, Error>>"),
    ("        command: Command,", "        plan: Plan,\n        command: Command,"),
    ("let result = isolation::run(&command, inputs, &cancel, &debt, owner.as_ref());", """
                    let result = fake::observe(plan, command, inputs, &cancel, &debt, owner.as_ref());"""),
    ("if result == Err(Error::Unknown)", "if fake::uncertain(&result)"),
    ("let _ = tx.send(result);", "if let Some(value) = result { let _ = tx.send(value); }"),
    ("-> Result<Effect, Error> {", "-> Result<CheckReceipt, Error> {"),
    ("if unknown { Err(Error::Unknown) } else { result }", "result"),
])

"""只向临时 SDK 的受管入口插入 D60 的试验点。"""
from pathlib import Path

path = Path("../src/harness/governance.rs")
text = path.read_text()


def replace(before, after):
    global text
    if text.count(before) != 1:
        raise ValueError(before)
    text = text.replace(before, after)


# 公开 Run 保持原有签名。新增入口通过私有参数携带本次唯一准入。
start = text.index("    pub async fn handle(")
end = text.index("        self.ui.verify()?;", start)
sig = text[start:end]
extra = "        duty: Option<&crate::harness::custody::Admission<'_>>,\n"
replace(sig, sig + "        self.with_duty(c, cancel, None).await\n    }\n" +
        sig.replace("pub async fn handle", "pub(super) async fn with_duty")
        .replace("    ) ->", extra + "    ) ->"))
for name in ("decide", "authorize", "record_decision", "execute_approved"):
    at = text.index("    fn " + name + "(" if name == "record_decision" else "    async fn " + name + "(")
    pos = text.index("    ) ->", at)
    text = text[:pos] + extra + text[pos:]
    at = text.index("self." + name + "(")
    pos = text.index(")", at)
    text = text[:pos] + ", duty" + text[pos:]
replace("        if approve {\n            self.session\n                .retain_execution()",
        """        if let Some(duty) = duty.filter(|_| approve) {
            duty.retain(self.session)?;
        } else if approve {
            self.session
                .retain_execution()""")
replace("        let out = match self.product.perform", """        if let Some(duty) = duty {
            duty.dispatch(self.session, cancel)?;
        }
        let out = match self.product.perform""")
replace("        self.record_result(call, &out)?;", """        if let Some(duty) = duty {
            duty.online(out.failed)?;
        }
        self.record_result(call, &out)?;""")
path.write_text(text)

# 对照受管写者真实来源，禁止同时保留进程内领取口。
with Path("../src/harness/session.rs").open("a") as stream:
    stream.write("""
impl Session {
    pub(super) fn custody_source(&self) -> std::result::Result<&std::fs::File, Error> {
        if self.recovery.is_some() {return Err(Error::State);}
        self.disk.as_ref().map(storage::Storage::custody_root).ok_or(Error::State)
    }
}
""")
with Path("../src/harness/storage.rs").open("a") as stream:
    stream.write("""
impl Storage {
    pub(super) fn custody_root(&self) -> &File { &self.dir }
}
""")

# 只有完整审批提案可以进入这条路径，观察和旧批准不能代替。
text=path.read_text()
end_of_approval="\n    }\n\n    fn record_decision"
replace("        Ok(approve)"+end_of_approval,"""        if approve && duty.is_some()
            && !self.current_plan(&plan, cancel).map_err(|_| Failure::Unresolved)? {
            return Err(Failure::Unresolved);
        }
        Ok(approve)"""+end_of_approval)
replace("        let (summary, version) = match self.inspect(c, cancel)? {",
"""        let request = self.inspect(c, cancel)?;
        if duty.is_some() && matches!(request, Request::Observed(_)) {
            return Err(Failure::Policy);
        }
        let (summary, version) = match request {""")
replace("        let window = Window::new(self.approval_timeout)?;",
"""        if let Some(duty) = duty
            && !duty.matches(call, summary, version, plan.impact.as_ref()) {
            return Err(Failure::Policy);
        }
        let window = Window::new(self.approval_timeout)?;""")
path.write_text(text)

use super::*;
use sha2::{Digest, Sha256};
pub struct Workspace {
    scope: uuid::Uuid,
    command: Command,
    files: BTreeMap<String, (bool, String)>,
}
impl Workspace {
    pub fn memory(files: Vec<(Grant, String)>, command: Command) -> Result<Self, Error> {
        if files.len() > 64
            || files.iter().any(|(_, s)| s.len() > 256 * 1024)
            || files.iter().map(|(_, s)| s.len()).sum::<usize>() > 4 * 1024 * 1024
            || command.timeout.is_zero()
            || command.timeout > Duration::from_secs(60)
        {
            return Err(Error::Limit);
        }
        if files.is_empty() || command.argv.is_empty() {
            return Err(Error::Denied);
        }
        let mut selected = BTreeMap::new();
        for (grant, text) in files {
            if grant.path.is_empty()
                || grant.path.chars().any(char::is_control)
                || grant.path.starts_with('.')
                || grant.path.contains('/')
                || selected
                    .insert(grant.path, (grant.writable, text))
                    .is_some()
            {
                return Err(Error::Denied);
            }
        }
        if command.argv.len() != 3
            || command.argv[0] != "/usr/bin/cmp"
            || !command.argv[1..]
                .iter()
                .all(|name| selected.contains_key(name))
        {
            return Err(Error::Denied);
        }
        Ok(Self {
            scope: uuid::Uuid::new_v4(),
            command,
            files: selected,
        })
    }
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }
    pub fn read(&self, path: &str) -> Result<String, Error> {
        self.files
            .get(path)
            .map(|(_, s)| s.clone())
            .ok_or(Error::Denied)
    }
    pub fn plan(&self, operation: Operation) -> Result<Plan, Error> {
        let preview = match &operation {
            Operation::Write { path, text } => {
                if !self.files.get(path).is_some_and(|e| e.0) {
                    return Err(Error::Denied);
                }
                let before = self.read(path)?;
                let size = self.files.values().map(|(_, s)| s.len()).sum::<usize>() - before.len()
                    + text.len();
                if text.len() > 256 * 1024 || size > 4 * 1024 * 1024 {
                    return Err(Error::Limit);
                }
                format!(
                    "只替换 {path}，上限 256 KiB\n{}",
                    similar::TextDiff::from_lines(&before, text)
                        .unified_diff()
                        .header(&format!("a/{path}"), &format!("b/{path}"))
                )
            }
            Operation::Check => format!(
                "只读验证 {:?}，输入 {:?}，限时 {:?}，无网络，输出各限 64 KiB，不回写仓库",
                self.command.argv,
                self.files().collect::<Vec<_>>(),
                self.command.timeout
            ),
        };
        let preview = visible(&preview);
        let version = format!(
            "{:x}",
            Sha256::digest(format!(
                "{:?}:{:?}:{operation:?}:{preview}",
                self.scope, self.files
            ))
        );
        Ok(Plan {
            operation,
            preview,
            version,
        })
    }
    pub async fn execute(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Effect, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let current = self.plan(plan.operation)?;
        if current.version != plan.version {
            return Err(Error::Conflict);
        }
        tokio::task::yield_now().await;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        match current.operation {
            Operation::Write { path, text } => {
                let dst = self.files.get_mut(&path).ok_or(Error::Denied)?;
                let before = std::mem::replace(&mut dst.1, text.clone());
                Ok(Effect::Written {
                    before,
                    after: text,
                    diff: plan.preview,
                })
            }
            Operation::Check => {
                let ok = self.read(&self.command.argv[1])? == self.read(&self.command.argv[2])?;
                Ok(Effect::Checked {
                    status: if ok { Status::Passed } else { Status::Failed },
                    stdout: "mock".into(),
                    stderr: String::new(),
                    stdout_truncated: false,
                    stderr_truncated: false,
                })
            }
        }
    }
}

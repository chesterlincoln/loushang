//! A read-only projection of committed work, separate from chat and model text.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub enum Stage {
    #[default]
    Open,
    Changed,
    Verified,
    Stale,
}
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Work {
    pub method: String,
    pub begin: u64,
    pub changes: Vec<u64>,
    pub baseline: Option<u64>,
    pub check: Option<u64>,
    pub stage: Stage,
}

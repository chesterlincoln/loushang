use crate::ai::{CatalogLayers, Declaration, LayeredCatalog};

/// 由宿主给出外部文件上限、总字节和单份 G03 限额。
#[derive(Clone, Copy, Debug)]
pub struct BatchLimits {
    pub documents: usize,
    pub bytes: usize,
    pub document: Limits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReloadError {
    InvalidLimits,
    Documents(Declaration),
    Bytes(Declaration),
    Document { at: Declaration, reason: Rejection },
}

impl fmt::Display for ReloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits => write!(f, "单份目录限额配置无效"),
            Self::Documents(at) => write!(f, "{at}超出文件总数上限"),
            Self::Bytes(at) => write!(f, "{at}超出本批字节总量"),
            Self::Document { at, reason } => write!(f, "{at}，{reason}"),
        }
    }
}
impl std::error::Error for ReloadError {}

/// 仅成功时同时替换目录及来源记录。读入、授权与写者互斥由宿主负责。
pub fn reload(
    active: &mut LayeredCatalog,
    layers: &CatalogLayers<'_>,
    limits: BatchLimits,
) -> Result<(), ReloadError> {
    limits
        .document
        .for_input(&[])
        .map_err(|_| ReloadError::InvalidLimits)?;
    let mut left = limits.bytes;
    for (index, (at, text)) in layers.documents().enumerate() {
        if index >= limits.documents {
            return Err(ReloadError::Documents(at));
        }
        left = left.checked_sub(text.len()).ok_or(ReloadError::Bytes(at))?;
        measure::check(text.as_bytes(), limits.document).map_err(|(reason, offset)| {
            ReloadError::Document {
                at,
                reason: limit(text, reason, offset),
            }
        })?;
    }
    let next = layers
        .build_with_origins()
        .map_err(|e| ReloadError::Document {
            at: e.at,
            reason: reject(e.error),
        })?;
    *active = next;
    Ok(())
}

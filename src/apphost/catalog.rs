//! 宿主显式提交一份外部声明，成功才取得完整候选。调用方先限制读取量。
use crate::ai::{Catalog, CatalogError, CatalogLayers, Declaration, LayeredCatalog};
use crate::foundation::json::{Error, Limits};
use std::fmt;

mod measure;

/// 单份候选的脱敏诊断。行从 1 开始，字节列可为 0。
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
#[non_exhaustive]
pub enum Rejection {
    InvalidLimits,
    /// 首个预算外字节，或超额项的起点。对象成员定位到键的起始引号。
    Limit {
        reason: Error,
        line: usize,
        column: usize,
    },
    /// 目录解析器在原始输入中发现错误的位置。
    Format {
        line: usize,
        column: usize,
    },
    InvalidCatalog,
    Duplicate,
    EndpointConflict,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLimits => write!(f, "目录限额配置无效"),
            Self::Limit {
                reason,
                line,
                column,
            } => write!(f, "目录超限 {reason}（行 {line}，字节列 {column}）"),
            Self::Format { line, column } => {
                write!(f, "目录格式错误（行 {line}，字节列 {column}）")
            }
            Self::InvalidCatalog => write!(f, "目录声明无效"),
            Self::Duplicate => write!(f, "重复的模型绑定"),
            Self::EndpointConflict => write!(f, "端点声明冲突"),
        }
    }
}
impl std::error::Error for Rejection {}

/// 只做严格追加，不覆盖同名模型，不授予发送权限。
///
/// 调用者先限制读取量并确认输入完整。限额按原始字节、深度和值数计，
/// 不改变目录价格的数值规则。成功后由宿主决定是否替换旧快照。
pub fn extend(current: &Catalog, input: &str, limits: Limits) -> Result<Catalog, Rejection> {
    check(input, limits)?;
    current.with_json(input).map_err(reject)
}

fn check(input: &str, limits: Limits) -> Result<(), Rejection> {
    measure::check(input.as_bytes(), limits)
        .map_err(|(reason, offset)| limit(input, reason, offset))
}

fn reject(err: CatalogError) -> Rejection {
    match err {
        CatalogError::InvalidData { line, column } => Rejection::Format { line, column },
        CatalogError::Duplicate(_) => Rejection::Duplicate,
        CatalogError::EndpointConflict => Rejection::EndpointConflict,
        _ => Rejection::InvalidCatalog,
    }
}

fn limit(input: &str, reason: Error, offset: usize) -> Rejection {
    if reason == Error::InvalidLimits {
        return Rejection::InvalidLimits;
    }
    // 字节上限可能落在多字节字符之间。
    let mut line = 1;
    let mut column = 0;
    for &byte in &input.as_bytes()[..offset] {
        if byte == b'\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    Rejection::Limit {
        reason,
        line,
        column,
    }
}

/// 由宿主给出外部文件上限、总字节和单份 G03 限额。
#[derive(Clone, Copy, Debug)]
pub struct BatchLimits {
    /// 用户和项目两层合计，0 表示不允许外部文档。
    pub documents: usize,
    /// 外部文档的 UTF-8 字节总数，包含空白。
    pub bytes: usize,
    pub document: Limits,
}

/// 先报告整批预检失败，全部预检通过后才报告解析及绑定错误。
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
///
/// 输入须已限读并按层排序。失败时当前快照不变，成功不授予发送权限。
pub fn reload(
    active: &mut LayeredCatalog,
    layers: &CatalogLayers<'_>,
    limits: BatchLimits,
) -> Result<(), ReloadError> {
    limits
        .document
        .for_input(&[])
        .map_err(|_| ReloadError::InvalidLimits)?;
    let mut remaining = limits;
    preflight(layers.user, Declaration::User, &mut remaining)?;
    preflight(layers.project, Declaration::Project, &mut remaining)?;
    let next = layers
        .build_with_origins()
        .map_err(|e| ReloadError::Document {
            at: e.at,
            reason: reject(e.error),
        })?;
    *active = next;
    Ok(())
}

fn preflight(
    documents: &[&str],
    origin: fn(usize) -> Declaration,
    remaining: &mut BatchLimits,
) -> Result<(), ReloadError> {
    for (index, text) in documents.iter().enumerate() {
        let at = origin(index);
        if remaining.documents == 0 {
            return Err(ReloadError::Documents(at));
        }
        remaining.documents -= 1;
        remaining.bytes = remaining
            .bytes
            .checked_sub(text.len())
            .ok_or(ReloadError::Bytes(at))?;
        check(text, remaining.document).map_err(|reason| ReloadError::Document { at, reason })?;
    }
    Ok(())
}

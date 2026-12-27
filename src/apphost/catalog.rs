//! 宿主显式提交一份外部声明，成功才取得完整候选。调用方先限制读取量。
use crate::ai::{Catalog, CatalogError};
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
    measure::check(input.as_bytes(), limits)
        .map_err(|(reason, offset)| limit(input, reason, offset))?;
    current.with_json(input).map_err(|err| match err {
        CatalogError::InvalidData { line, column } => Rejection::Format { line, column },
        CatalogError::Duplicate(_) => Rejection::Duplicate,
        CatalogError::EndpointConflict => Rejection::EndpointConflict,
        _ => Rejection::InvalidCatalog,
    })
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

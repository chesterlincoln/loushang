//! 一份完整 JSON 的严格解码、构造和紧凑编码。
//!
//! 先限制读取量，再交给 [Json::decode]。数字保留原文，对象保留成员顺序。
//! 使用 [Json::kind] 核查业务类型和范围，格式有效不意味着操作已获准。

use std::fmt;

mod decode;
mod encode;
mod number;

/// 一次调用的预算。默认限制为 1 MiB、64 层和 65,536 个值。
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// 输入或紧凑输出的 UTF-8 字节数，1 字节至 8 MiB。
    pub bytes: usize,
    /// 含根的最大深度，1 至 96。
    pub depth: usize,
    /// 值总数，含根与容器、不含键，1 至 131,072。
    pub values: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            bytes: 1 << 20,
            depth: 64,
            values: 65_536,
        }
    }
}

impl Limits {
    fn checked(self) -> Result<Self, Error> {
        if (1..=8_388_608).contains(&self.bytes)
            && (1..=96).contains(&self.depth)
            && (1..=131_072).contains(&self.values)
        {
            Ok(self)
        } else {
            Err(Error::InvalidLimits)
        }
    }

    /// 在任何领域解析前核对整份输入，保留配置错误优先的顺序。
    pub(crate) fn for_input(self, bytes: &[u8]) -> Result<Self, Error> {
        let budget = self.checked()?;
        if bytes.len() > budget.bytes {
            return Err(Error::Bytes);
        }
        Ok(budget)
    }

    pub(crate) fn enter(&mut self, depth: usize) -> Result<(), Error> {
        if depth > self.depth {
            return Err(Error::Depth);
        }
        self.values = self.values.checked_sub(1).ok_or(Error::Values)?;
        Ok(())
    }
}

/// 错误只携带原因分类，避免在诊断中泄露键名或内容。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// 预算不在允许范围内。
    InvalidLimits,
    /// 超出输入或输出的字节上限。
    Bytes,
    /// 嵌套过深。
    Depth,
    /// 值数超限。
    Values,
    /// 同一对象出现解码后相同的键。
    DuplicateKey,
    /// 输入不是一份完整的 UTF-8 JSON。
    Syntax,
    /// 数字超过 128 字节、范围或精度不符，或本地数字草稿非法。
    Number,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JSON {self:?}")
    }
}

impl std::error::Error for Error {}

/// 自有、受检的 JSON 值。相等性包含成员顺序和数字原文。
#[derive(Clone, PartialEq, Eq)]
pub struct Json(Kind);

/// 构造用的草稿或受检值的只读视图。
#[derive(Clone, PartialEq, Eq)]
pub enum Kind {
    Null,
    Bool(bool),
    /// 纯整数介于 i64 最小值和 u64 最大值之间。小数与指数的十进制值
    /// 必须与其有限 f64 的 Display 表示一致。存储和输出保留原词法。
    Number(String),
    String(String),
    Array(Vec<Json>),
    /// 按插入顺序保留所有成员，重复的字段名会使整个对象无效。
    Object(Vec<(String, Json)>),
}

impl fmt::Debug for Json {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Json(..)")
    }
}

impl Json {
    /// 解码完整字节串，外层空白也计入预算。
    pub fn decode(bytes: &[u8], limits: Limits) -> Result<Self, Error> {
        decode::document(bytes, limits.for_input(bytes)?)
    }

    /// 检查整棵树和紧凑编码长度，不保留临时编码。
    pub fn new(kind: Kind, limits: Limits) -> Result<Self, Error> {
        encode::visit(&kind, limits.checked()?, None)?;
        Ok(Self(kind))
    }

    /// 借用内容。调用者负责检查业务字段并保护敏感内容。
    pub fn kind(&self) -> &Kind {
        &self.0
    }

    /// 按本次预算生成紧凑 UTF-8，失败时原值仍可使用。
    pub fn encode(&self, limits: Limits) -> Result<String, Error> {
        let mut bytes = Vec::new();
        encode::visit(self.kind(), limits.checked()?, Some(&mut bytes))?;
        String::from_utf8(bytes).map_err(|_| Error::Syntax)
    }
}

//! 按词法区分整数与十进制数。不借助 serde_json::Value 推断数字类型。
use super::Error;

pub(super) fn token_byte(byte: u8) -> bool {
    matches!(byte, b'-' | b'+' | b'e' | b'E' | b'.' | b'0'..=b'9')
}

pub(super) fn validate(text: &str, malformed: Error) -> Result<(), Error> {
    if text.len() > 128 {
        return Err(Error::Number);
    }
    // 只允许数字词法使用的字符，再由 JSON 解析器校验一个完整标量。
    // IgnoredAny 检查语法，不预先舍入大整数或依赖内部的精度标记。
    if !text.bytes().all(token_byte) || serde_json::from_str::<serde::de::IgnoredAny>(text).is_err()
    {
        return Err(malformed);
    }
    if !text.contains(['e', 'E', '.']) {
        if text.starts_with('-') {
            text.parse::<i64>().map_err(|_| Error::Number)?;
        } else {
            text.parse::<u64>().map_err(|_| Error::Number)?;
        }
        return Ok(());
    }

    let input = decimal(text).ok_or(Error::Number)?;
    if input.0.is_empty() {
        return Ok(()); // 合法零值可附带任意长度上限内的指数。
    }
    let number = text.parse::<f64>().map_err(|_| Error::Number)?;
    if !number.is_finite() || decimal(&number.to_string()) != Some(input) {
        return Err(Error::Number);
    }
    Ok(())
}

// 只比较同一个数转换前后的绝对值，符号由原文保留。
// 以非零首尾的十进制数字串和十次幂比较，避免用浮点运算验证精度。
fn decimal(text: &str) -> Option<(String, i32)> {
    let (base, exponent) = text.split_once(['E', 'e']).unwrap_or((text, "0"));
    let fraction = base.split_once('.').map_or(0, |(_, part)| part.len());
    let digits = base.trim_start_matches('-').replace('.', "");
    let significant = digits.trim_start_matches('0');
    if significant.is_empty() {
        return Some((String::new(), 0));
    }
    let clean = significant.trim_end_matches('0');
    let scale = exponent
        .parse::<i32>()
        .ok()?
        .checked_sub(fraction as i32)?
        .checked_add((significant.len() - clean.len()) as i32)?;
    Some((clean.to_owned(), scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equivalent_spellings_have_the_same_decimal_scale() {
        assert_eq!(decimal("0.0001200e+4"), decimal("1.2"));
        assert_eq!(decimal("12.000e-3"), decimal("0.012"));
        assert_eq!(decimal("12000000.0"), decimal("12e6"));
        assert_ne!(decimal("1.0000000000000001"), decimal("1"));
        assert_eq!(decimal("1.1e-2147483648"), None);
        assert_eq!(decimal("10e2147483647"), None);
    }
}

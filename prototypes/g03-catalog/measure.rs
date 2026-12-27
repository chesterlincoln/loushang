//! 只计量，不证明格式、数字或键有效。随后必须按领域契约解析相同原文。
use super::{Error, Limits};

pub(crate) fn check(bytes: &[u8], limits: Limits) -> Result<(), (Error, usize)> {
    let mut remaining = limits.checked().map_err(|err| (err, 0))?;
    if bytes.len() > limits.bytes {
        return Err((Error::Bytes, limits.bytes));
    }
    let mut depth = 1usize;
    let mut next = true;
    let mut input = bytes.iter().copied().enumerate();
    while let Some((offset, byte)) = input.next() {
        match byte {
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                next = false;
                continue;
            }
            b',' => {
                next = true;
                continue;
            }
            _ => {}
        }
        // 对象按整个成员计一个值，成员位置取键的起点。冒号后不重复扣减。
        if next {
            remaining.enter(depth).map_err(|err| (err, offset))?;
        }
        next = matches!(byte, b'[' | b'{');
        if next {
            depth += 1;
        } else if byte == b'"' {
            skip_string(&mut input);
        }
    }
    Ok(())
}

fn skip_string(input: &mut impl Iterator<Item = (usize, u8)>) {
    while let Some((_, byte)) = input.next() {
        match byte {
            b'"' => break,
            b'\\' => {
                input.next();
            }
            _ => {}
        }
    }
}

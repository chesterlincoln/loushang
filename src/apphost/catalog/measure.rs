//! 非递归地计量一份原文。随后必须按领域契约解析同一输入。
//! 不校验语法、数字或键，畸形输入也可能先触发限额。
use super::{Error, Limits};

/// 返回失败类别及原文中的字节偏移。限额配置无效时偏移无意义。
pub(super) fn check(bytes: &[u8], limits: Limits) -> Result<(), (Error, usize)> {
    let mut remaining = limits.for_input(bytes).map_err(|err| {
        let offset = if err == Error::Bytes { limits.bytes } else { 0 };
        (err, offset)
    })?;
    visit(bytes, &mut remaining)
}

fn visit(bytes: &[u8], remaining: &mut Limits) -> Result<(), (Error, usize)> {
    let mut depth = 1usize;
    let mut item_start = true;
    let mut input = bytes.iter().copied().enumerate();
    while let Some((offset, byte)) = next_token(&mut input) {
        match byte {
            b']' | b'}' => {
                depth = depth.saturating_sub(1);
                item_start = false;
            }
            b',' => item_start = true,
            _ => {
                // 根、数组元素或对象成员。对象在键起点计一次，冒号后不重复扣减。
                if item_start {
                    remaining.enter(depth).map_err(|err| (err, offset))?;
                }
                item_start = matches!(byte, b'[' | b'{');
                if item_start {
                    depth += 1;
                }
            }
        }
    }
    Ok(())
}

// 引号内的结构字符无效。跳过转义对，保留起始引号的原始位置。
fn next_token(input: &mut impl Iterator<Item = (usize, u8)>) -> Option<(usize, u8)> {
    let token = input.find(|&(_, b)| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))?;
    if token.1 == b'"' {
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
    Some(token)
}

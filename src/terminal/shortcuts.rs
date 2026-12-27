//! Keep key names with their effects, leaving the last terminal cell unused.
use unicode_width::UnicodeWidthStr;

pub(super) fn row(columns: u16, can_request_stop: bool) -> &'static str {
    let choices = if can_request_stop {
        [
            "Enter 提交  Esc 清空并请求停止  PgUp/PgDn 滚动  Ctrl+C 退出",
            "Enter 提交  Esc 清空并请求停止  Ctrl+C 退出",
            "Esc 清空并请求停止  Ctrl+C 退出",
        ]
    } else {
        [
            "Enter 提交  Esc 清空  PgUp/PgDn 滚动  Ctrl+C 退出",
            "Enter 提交  Esc 清空  Ctrl+C 退出",
            "Esc 清空  Ctrl+C 退出",
        ]
    };
    choices
        .into_iter()
        .chain(["Ctrl+C 退出"])
        .find(|line| line.width() < usize::from(columns))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserve_one_cell_and_hide_whole_actions_on_resize() {
        for (stoppable, widths) in [(false, [11, 21, 33, 49]), (true, [11, 31, 43, 59])] {
            for columns in 0..=80 {
                let label = row(columns, stoppable);
                let groups = widths.partition_point(|&width| width < columns);
                assert_eq!(label.split("  ").filter(|s| !s.is_empty()).count(), groups);
                assert!(label.width() <= usize::from(columns.saturating_sub(1)));
                assert_eq!(label.ends_with("Ctrl+C 退出"), groups > 0);
                assert_eq!(label.contains("Esc 清空"), groups >= 2);
                assert_eq!(label.contains("并请求停止"), groups >= 2 && stoppable);
                assert_eq!(label.starts_with("Enter 提交"), groups >= 3);
                assert_eq!(label.contains("PgUp/PgDn 滚动"), groups == 4);
            }
        }
    }
}

//! 模仿 iOS 备忘录与旧版 `lonanote_rn` 的跨端日期显示与分组算法。
//!
//! - 列表副标题相对日期：当天显示 `HH:MM`，昨天显示「昨天 / Yesterday」，
//!   2~6 天前显示星期几，7 天及以上或未来日期显示 `YYYY/MM/DD`。
//! - 详情页完整时间：显示本地 `YYYY/MM/DD HH:MM`。
//! - 日期分组：按设备本地日历自然日分为「今天 / 昨天 / 过去 7 天 / 过去 30 天 / 同年月份 / 往年年份 / 日期未知」，
//!   支持按排序方向升序或降序排列分组，未知日期始终置底且组内保持输入顺序。

use crate::i18n::{Locale, t};
use chrono::{DateTime, Datelike, Local, TimeZone, Timelike, Weekday};
use std::cmp::Ordering;
use std::collections::HashMap;

/// 日期分组的排列方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateGroupDirection {
    Ascending,
    Descending,
}

/// 日期分组结果区块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateGroupSection<T> {
    pub id: String,
    pub title: String,
    pub representative_timestamp: Option<u64>,
    pub items: Vec<T>,
}

/// 兼容秒级与毫秒级 Unix 时间戳，统一转换为毫秒。
pub fn normalize_timestamp_ms(ts: u64) -> u64 {
    if ts < 10_000_000_000 {
        ts.saturating_mul(1000)
    } else {
        ts
    }
}

/// 将可选 Unix 时间戳（自动兼容秒/毫秒）转换为设备本地 `DateTime<Local>`。
pub fn timestamp_to_local_datetime(ts_raw: Option<u64>) -> Option<DateTime<Local>> {
    let raw = ts_raw?;
    let ms = i64::try_from(normalize_timestamp_ms(raw)).ok()?;
    Local.timestamp_millis_opt(ms).single()
}

/// 比较可选时间戳：无论升序还是降序，`None` 始终排在末尾。
pub fn compare_optional_timestamps(
    left: Option<u64>,
    right: Option<u64>,
    descending: bool,
) -> Ordering {
    match (
        left.map(normalize_timestamp_ms),
        right.map(normalize_timestamp_ms),
    ) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(l), Some(r)) => {
            if descending {
                r.cmp(&l)
            } else {
                l.cmp(&r)
            }
        }
    }
}

fn weekday_label(weekday: Weekday, locale: Locale) -> &'static str {
    match weekday {
        Weekday::Mon => t(locale, "星期一", "Monday"),
        Weekday::Tue => t(locale, "星期二", "Tuesday"),
        Weekday::Wed => t(locale, "星期三", "Wednesday"),
        Weekday::Thu => t(locale, "星期四", "Thursday"),
        Weekday::Fri => t(locale, "星期五", "Friday"),
        Weekday::Sat => t(locale, "星期六", "Saturday"),
        Weekday::Sun => t(locale, "星期日", "Sunday"),
    }
}

fn month_label(month: u32, locale: Locale) -> String {
    if locale.is_zh() {
        format!("{month}月")
    } else {
        match month {
            1 => "January",
            2 => "February",
            3 => "March",
            4 => "April",
            5 => "May",
            6 => "June",
            7 => "July",
            8 => "August",
            9 => "September",
            10 => "October",
            11 => "November",
            12 => "December",
            _ => "",
        }
        .to_string()
    }
}

/// 按给定基准时间 `now` 将时间戳格式化为 iOS 备忘录风格相对日期。
///
/// - 当天：`HH:MM`
/// - 昨天：`昨天` / `Yesterday`
/// - 2~6 天前：星期几（如 `星期二` / `Tuesday`）
/// - 7 天及以上或未来日期：`YYYY/MM/DD`
/// - 无法解析或为 `None`：返回 `None`，由调用方决定语义化占位文案。
pub fn format_timestamp_relative_at(
    ts_raw: Option<u64>,
    now: DateTime<Local>,
    locale: Locale,
) -> Option<String> {
    let dt = timestamp_to_local_datetime(ts_raw)?;
    let day_diff = (now.date_naive() - dt.date_naive()).num_days();
    if day_diff == 0 {
        return Some(format!("{:02}:{:02}", dt.hour(), dt.minute()));
    }
    if day_diff == 1 {
        return Some(t(locale, "昨天", "Yesterday").to_string());
    }
    if (2..7).contains(&day_diff) {
        return Some(weekday_label(dt.weekday(), locale).to_string());
    }
    Some(format!(
        "{:04}/{:02}/{:02}",
        dt.year(),
        dt.month(),
        dt.day()
    ))
}

/// 按当前本地时间格式化为 iOS 备忘录风格相对日期。
pub fn format_timestamp_relative(ts_raw: Option<u64>, locale: Locale) -> Option<String> {
    format_timestamp_relative_at(ts_raw, Local::now(), locale)
}

/// 格式化 Unix 时间戳（自动兼容秒/毫秒）为完整本地日期时间 `YYYY/MM/DD HH:MM`。
pub fn format_timestamp_full_datetime(ts_raw: Option<u64>, locale: Locale) -> String {
    match timestamp_to_local_datetime(ts_raw) {
        Some(dt) => format!(
            "{:04}/{:02}/{:02} {:02}:{:02}",
            dt.year(),
            dt.month(),
            dt.day(),
            dt.hour(),
            dt.minute()
        ),
        None => t(locale, "未知", "Unknown").to_string(),
    }
}

/// 格式化 Unix 时间戳（自动兼容秒/毫秒）为 `YYYY/MM/DD`。
pub fn format_timestamp_date(ts_raw: Option<u64>, locale: Locale) -> String {
    match timestamp_to_local_datetime(ts_raw) {
        Some(dt) => format!("{:04}/{:02}/{:02}", dt.year(), dt.month(), dt.day()),
        None => t(locale, "未知日期", "Unknown date").to_string(),
    }
}

fn date_group_meta(
    ts_raw: Option<u64>,
    now: DateTime<Local>,
    locale: Locale,
) -> (String, String, Option<u64>) {
    let Some(dt) = timestamp_to_local_datetime(ts_raw) else {
        return (
            "unknown".to_string(),
            t(locale, "日期未知", "Unknown Date").to_string(),
            None,
        );
    };
    let normalized_ms = ts_raw.map(normalize_timestamp_ms);
    let day_diff = (now.date_naive() - dt.date_naive()).num_days();
    if day_diff == 0 {
        return (
            "today".to_string(),
            t(locale, "今天", "Today").to_string(),
            normalized_ms,
        );
    }
    if day_diff == 1 {
        return (
            "yesterday".to_string(),
            t(locale, "昨天", "Yesterday").to_string(),
            normalized_ms,
        );
    }
    if (2..7).contains(&day_diff) {
        return (
            "past-7-days".to_string(),
            t(locale, "过去 7 天", "Previous 7 Days").to_string(),
            normalized_ms,
        );
    }
    if (7..30).contains(&day_diff) {
        return (
            "past-30-days".to_string(),
            t(locale, "过去 30 天", "Previous 30 Days").to_string(),
            normalized_ms,
        );
    }
    if dt.year() == now.year() {
        let month = dt.month();
        return (
            format!("month-{month}"),
            month_label(month, locale),
            normalized_ms,
        );
    }
    let year = dt.year();
    let title = if locale.is_zh() {
        format!("{year}年")
    } else {
        year.to_string()
    };
    (format!("year-{year}"), title, normalized_ms)
}

/// 按设备本地日历自然日对任意条目分组。
///
/// - 未知日期始终位于末尾；
/// - 组内条目顺序保持输入顺序；
/// - 分组之间根据 `direction` 按组代表时间戳升序或降序排列。
pub fn group_items_by_date_at<T, F>(
    items: Vec<T>,
    mut get_timestamp: F,
    direction: DateGroupDirection,
    now: DateTime<Local>,
    locale: Locale,
) -> Vec<DateGroupSection<T>>
where
    F: FnMut(&T) -> Option<u64>,
{
    let mut index_by_id: HashMap<String, usize> = HashMap::new();
    let mut sections: Vec<DateGroupSection<T>> = Vec::new();

    for item in items {
        let ts_raw = get_timestamp(&item);
        let (id, title, normalized_ms) = date_group_meta(ts_raw, now, locale);
        if let Some(&idx) = index_by_id.get(&id) {
            let section = &mut sections[idx];
            section.items.push(item);
            if let Some(ts) = normalized_ms {
                section.representative_timestamp = Some(match section.representative_timestamp {
                    None => ts,
                    Some(prev) => match direction {
                        DateGroupDirection::Ascending => prev.min(ts),
                        DateGroupDirection::Descending => prev.max(ts),
                    },
                });
            }
        } else {
            let idx = sections.len();
            index_by_id.insert(id.clone(), idx);
            sections.push(DateGroupSection {
                id,
                title,
                representative_timestamp: normalized_ms,
                items: vec![item],
            });
        }
    }

    let descending = direction == DateGroupDirection::Descending;
    sections.sort_by(|left, right| {
        compare_optional_timestamps(
            left.representative_timestamp,
            right.representative_timestamp,
            descending,
        )
    });
    sections
}

/// 使用当前本地时间执行日期分组。
pub fn group_items_by_date<T, F>(
    items: Vec<T>,
    get_timestamp: F,
    direction: DateGroupDirection,
    locale: Locale,
) -> Vec<DateGroupSection<T>>
where
    F: FnMut(&T) -> Option<u64>,
{
    group_items_by_date_at(items, get_timestamp, direction, Local::now(), locale)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local_dt(y: i32, m: u32, d: u32, hh: u32, mm: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(y, m, d, hh, mm, 0).single().unwrap()
    }

    fn ms(dt: DateTime<Local>) -> u64 {
        dt.timestamp_millis() as u64
    }

    #[test]
    fn formats_relative_dates_like_ios_notes_across_locales() {
        // 2027-01-02 是星期六
        let now = local_dt(2027, 1, 2, 19, 38);

        // 当天显示具体时间 HH:MM（兼容秒级和毫秒级时间戳）
        let today = local_dt(2027, 1, 2, 9, 5);
        assert_eq!(
            format_timestamp_relative_at(Some(ms(today)), now, Locale::Zh).as_deref(),
            Some("09:05")
        );
        assert_eq!(
            format_timestamp_relative_at(Some(today.timestamp() as u64), now, Locale::En)
                .as_deref(),
            Some("09:05")
        );

        // 昨天显示 昨天 / Yesterday（跨零点按自然日而非 24 小时）
        let yesterday = local_dt(2027, 1, 1, 23, 59);
        assert_eq!(
            format_timestamp_relative_at(Some(ms(yesterday)), now, Locale::Zh).as_deref(),
            Some("昨天")
        );
        assert_eq!(
            format_timestamp_relative_at(Some(ms(yesterday)), now, Locale::En).as_deref(),
            Some("Yesterday")
        );

        // 2~6 天前显示星期几（2026-12-29 是星期二，距 2027-01-02 为 4 天）
        let four_days_ago = local_dt(2026, 12, 29, 14, 20);
        assert_eq!(
            format_timestamp_relative_at(Some(ms(four_days_ago)), now, Locale::Zh).as_deref(),
            Some("星期二")
        );
        assert_eq!(
            format_timestamp_relative_at(Some(ms(four_days_ago)), now, Locale::En).as_deref(),
            Some("Tuesday")
        );

        // 7 天及以上显示 YYYY/MM/DD
        let twenty_days_ago = local_dt(2026, 12, 13, 18, 0);
        assert_eq!(
            format_timestamp_relative_at(Some(ms(twenty_days_ago)), now, Locale::Zh).as_deref(),
            Some("2026/12/13")
        );
        assert_eq!(
            format_timestamp_relative_at(Some(ms(twenty_days_ago)), now, Locale::En).as_deref(),
            Some("2026/12/13")
        );

        // 未知时间戳返回 None
        assert_eq!(format_timestamp_relative_at(None, now, Locale::Zh), None);
    }

    #[test]
    fn formats_full_datetime_with_hour_and_minute() {
        let dt = local_dt(2027, 1, 2, 19, 38);
        assert_eq!(
            format_timestamp_full_datetime(Some(ms(dt)), Locale::Zh),
            "2027/01/02 19:38"
        );
        assert_eq!(
            format_timestamp_full_datetime(Some(dt.timestamp() as u64), Locale::En),
            "2027/01/02 19:38"
        );
        assert_eq!(format_timestamp_full_datetime(None, Locale::Zh), "未知");
        assert_eq!(format_timestamp_full_datetime(None, Locale::En), "Unknown");
    }

    #[test]
    fn groups_items_by_calendar_day_in_both_directions_with_unknown_last() {
        let now = local_dt(2027, 5, 20, 18, 0);
        let items = vec![
            ("unknown", None),
            ("today-a", Some(ms(local_dt(2027, 5, 20, 10, 0)))),
            ("today-b", Some(ms(local_dt(2027, 5, 20, 17, 0)))),
            ("yesterday", Some(ms(local_dt(2027, 5, 19, 23, 0)))),
            ("past7", Some(ms(local_dt(2027, 5, 15, 12, 0)))),
            ("past30", Some(ms(local_dt(2027, 5, 1, 12, 0)))),
            ("feb", Some(ms(local_dt(2027, 2, 10, 12, 0)))),
            ("year2026", Some(ms(local_dt(2026, 11, 8, 12, 0)))),
        ];

        let desc = group_items_by_date_at(
            items.clone(),
            |item| item.1,
            DateGroupDirection::Descending,
            now,
            Locale::Zh,
        );
        assert_eq!(
            desc.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
            vec![
                "今天",
                "昨天",
                "过去 7 天",
                "过去 30 天",
                "2月",
                "2026年",
                "日期未知"
            ]
        );
        // 组内顺序保持输入顺序
        assert_eq!(
            desc[0].items.iter().map(|i| i.0).collect::<Vec<_>>(),
            vec!["today-a", "today-b"]
        );

        let asc = group_items_by_date_at(
            items.clone(),
            |item| item.1,
            DateGroupDirection::Ascending,
            now,
            Locale::En,
        );
        assert_eq!(
            asc.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(),
            vec![
                "2026",
                "February",
                "Previous 30 Days",
                "Previous 7 Days",
                "Yesterday",
                "Today",
                "Unknown Date"
            ]
        );
    }
}

//! Timestamp parsing and calendar helpers without external date crates.
//!
//! energylens works in local wall-clock time: a timezone offset in the data is
//! read but not applied, because tariffs and load profiles follow local time.

/// A parsed timestamp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ts {
    /// Wall-clock seconds since 1970-01-01 as written in the file.
    pub local: i64,
    /// Offset from UTC in minutes, if the text carried one.
    pub offset_min: Option<i32>,
    /// False when the text was a date without a time of day.
    pub has_time: bool,
}

impl Ts {
    /// Unix seconds (UTC).
    pub fn epoch(&self) -> i64 {
        self.local - self.offset_min.unwrap_or(0) as i64 * 60
    }
}

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn zone_offset(z: &str) -> Option<Option<i32>> {
    // Some(Some(off)) = known zone, Some(None) = zone word we accept but cannot resolve.
    let off = match z.to_ascii_uppercase().as_str() {
        "UTC" | "GMT" | "Z" => 0,
        "KST" | "JST" => 540,
        "CST" => -360,
        "CDT" => -300,
        "EST" => -300,
        "EDT" => -240,
        "MST" => -420,
        "MDT" => -360,
        "PST" => -480,
        "PDT" => -420,
        "CET" => 60,
        "CEST" => 120,
        "BST" => 60,
        "SGT" | "HKT" | "AWST" => 480,
        "IST" => 330,
        "AEST" => 600,
        _ => {
            if z.len() >= 2 && z.len() <= 5 && z.chars().all(|c| c.is_ascii_alphabetic()) {
                return Some(None);
            }
            return None;
        }
    };
    Some(Some(off))
}

fn month_from_name(w: &str) -> Option<u32> {
    const M: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let l = w.to_ascii_lowercase();
    if l.len() < 3 {
        return None;
    }
    M.iter().position(|m| l.starts_with(m)).map(|i| i as u32 + 1)
}

/// Strip a trailing numeric offset like `+09:00`, `+0900`, `-05` or `Z`.
fn strip_numeric_offset(s: &str) -> (String, Option<i32>) {
    let b = s.as_bytes();
    let n = b.len();
    if n > 10 && (b[n - 1] == b'Z' || b[n - 1] == b'z') && b[n - 2].is_ascii_digit() {
        return (s[..n - 1].to_string(), Some(0));
    }
    for (len, colon) in [(6usize, true), (5, false), (3, false)] {
        if n <= len + 8 || !s.is_char_boundary(n - len) {
            continue;
        }
        let tail = &s[n - len..];
        let tb = tail.as_bytes();
        if tb[0] != b'+' && tb[0] != b'-' {
            continue;
        }
        let digits: String = tail[1..].chars().filter(|c| *c != ':').collect();
        if colon && tb[3] != b':' {
            continue;
        }
        if !digits.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        // The sign must follow the time part (a digit or space), not be a date separator.
        let before = &s[..n - len];
        if !before.contains(':') {
            continue;
        }
        let Ok(hh) = digits[..2].parse::<i32>() else { continue };
        let hh = hh.min(14);
        let mm: i32 = if digits.len() >= 4 { digits[2..4].parse().unwrap_or(0) } else { 0 };
        let sign = if tb[0] == b'-' { -1 } else { 1 };
        return (before.trim_end().to_string(), Some(sign * (hh * 60 + mm)));
    }
    (s.to_string(), None)
}

/// Parse a timestamp in the common shapes found in BMS exports.
pub fn parse_ts(raw: &str) -> Option<Ts> {
    let s = raw.trim().trim_matches('"').trim();
    if s.len() < 6 {
        return None;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        let n: i64 = s.parse().ok()?;
        return match s.len() {
            10 => Some(Ts { local: n, offset_min: Some(0), has_time: true }),
            13 => Some(Ts { local: n / 1000, offset_min: Some(0), has_time: true }),
            _ => None,
        };
    }
    let (s, mut offset) = strip_numeric_offset(s);
    let mut words: Vec<String> = Vec::new();
    let mut nums: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_digit = false;
    let flush = |cur: &mut String, cur_digit: bool, words: &mut Vec<String>, nums: &mut Vec<String>| {
        if !cur.is_empty() {
            if cur_digit {
                nums.push(std::mem::take(cur));
            } else {
                words.push(std::mem::take(cur));
            }
        }
    };
    for c in s.chars() {
        // Korean date/time unit markers act as separators.
        let is_sep = matches!(c, '년' | '월' | '일' | '시' | '분' | '초');
        if c.is_ascii_digit() {
            if !cur_digit {
                flush(&mut cur, cur_digit, &mut words, &mut nums);
            }
            cur_digit = true;
            cur.push(c);
        } else if c.is_alphabetic() && !is_sep {
            if cur_digit {
                flush(&mut cur, cur_digit, &mut words, &mut nums);
            }
            cur_digit = false;
            cur.push(c);
        } else {
            flush(&mut cur, cur_digit, &mut words, &mut nums);
            cur_digit = false;
        }
    }
    flush(&mut cur, cur_digit, &mut words, &mut nums);

    let mut pm = None;
    let mut month_name = None;
    for w in words.iter() {
        let u = w.to_ascii_uppercase();
        match u.as_str() {
            "AM" | "오전" => pm = Some(false),
            "PM" | "오후" => pm = Some(true),
            "T" => {}
            _ => {
                if let Some(m) = month_from_name(w) {
                    if month_name.is_none() && w.len() <= 9 {
                        month_name = Some(m);
                        continue;
                    }
                }
                if matches!(u.as_str(), "MON" | "TUE" | "WED" | "THU" | "FRI" | "SAT" | "SUN")
                    || matches!(w.as_str(), "월" | "화" | "수" | "목" | "금" | "토" | "일")
                {
                    continue;
                }
                match zone_offset(w) {
                    Some(z) => {
                        if offset.is_none() {
                            offset = z;
                        }
                    }
                    None => return None,
                }
            }
        }
    }
    let num = |i: usize| -> Option<i64> { nums.get(i)?.parse().ok() };
    let (y, m, d, rest) = if let Some(m) = month_name {
        if nums.len() < 2 {
            return None;
        }
        if nums[0].len() == 4 {
            (num(0)?, m as i64, num(1)?, 2)
        } else {
            let mut y = num(1)?;
            if nums[1].len() <= 2 {
                y += 2000;
            }
            (y, m as i64, num(0)?, 2)
        }
    } else {
        if nums.len() < 3 {
            return None;
        }
        if nums[0].len() == 4 {
            (num(0)?, num(1)?, num(2)?, 3)
        } else if nums[2].len() == 4 && nums[0].len() <= 2 && nums[1].len() <= 2 {
            let (a, b) = (num(0)?, num(1)?);
            if a > 12 {
                (num(2)?, b, a, 3)
            } else {
                (num(2)?, a, b, 3)
            }
        } else {
            return None;
        }
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1900..=2200).contains(&y) {
        return None;
    }
    let t: Vec<i64> = nums[rest..].iter().take(3).filter_map(|x| x.parse().ok()).collect();
    let has_time = !t.is_empty();
    let mut h = *t.first().unwrap_or(&0);
    let mi = *t.get(1).unwrap_or(&0);
    let se = *t.get(2).unwrap_or(&0);
    match pm {
        Some(true) if h < 12 => h += 12,
        Some(false) if h == 12 => h = 0,
        _ => {}
    }
    if h > 24 || mi > 59 || se > 60 {
        return None;
    }
    let local = days_from_civil(y, m as u32, d as u32) * 86_400 + h * 3600 + mi * 60 + se;
    Some(Ts { local, offset_min: offset, has_time })
}

/// Parse a time of day like `13:05`, `1:05:00 PM` or `오후 1:05`. Returns seconds.
pub fn parse_time_of_day(raw: &str) -> Option<i64> {
    let s = raw.trim().trim_matches('"').trim();
    let mut pm = None;
    let mut core = s.to_string();
    for (k, v) in [("AM", false), ("PM", true), ("am", false), ("pm", true), ("오전", false), ("오후", true)] {
        if core.contains(k) {
            pm = Some(v);
            core = core.replace(k, "");
        }
    }
    let parts: Vec<&str> = core.trim().split(':').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let mut h: i64 = parts[0].trim().parse().ok()?;
    let m: i64 = parts[1].trim().parse().ok()?;
    let sec: f64 = parts.get(2).map(|x| x.trim().parse().ok()).unwrap_or(Some(0.0))?;
    match pm {
        Some(true) if h < 12 => h += 12,
        Some(false) if h == 12 => h = 0,
        _ => {}
    }
    if h > 24 || m > 59 {
        return None;
    }
    Some(h * 3600 + m * 60 + sec as i64)
}

/// Format Unix seconds as wall time at the given offset: `YYYY-MM-DD HH:MM`.
pub fn fmt_ts(epoch: i64, offset_min: i32) -> String {
    let l = epoch + offset_min as i64 * 60;
    let (y, m, d) = civil_from_days(l.div_euclid(86_400));
    let s = l.rem_euclid(86_400);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, (s % 3600) / 60)
}

/// ISO-8601 with seconds and, when known, the offset.
pub fn fmt_iso(epoch: i64, offset_min: Option<i32>) -> String {
    let off = offset_min.unwrap_or(0);
    let l = epoch + off as i64 * 60;
    let (y, m, d) = civil_from_days(l.div_euclid(86_400));
    let s = l.rem_euclid(86_400);
    let base = format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60);
    match offset_min {
        None => base,
        Some(o) => {
            let sign = if o < 0 { '-' } else { '+' };
            format!("{base}{sign}{:02}:{:02}", o.abs() / 60, o.abs() % 60)
        }
    }
}

/// Day number (days since 1970-01-01) of a wall-clock second count.
pub fn day_of(local: i64) -> i64 {
    local.div_euclid(86_400)
}

/// Weekday of a day number: 0 = Monday … 6 = Sunday.
pub fn weekday(day: i64) -> u32 {
    (day + 3).rem_euclid(7) as u32
}

pub fn hour_of(local: i64) -> u32 {
    (local.rem_euclid(86_400) / 3600) as u32
}

pub fn fmt_date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `YYYY-MM` for a day number.
pub fn fmt_month(day: i64) -> String {
    let (y, m, _) = civil_from_days(day);
    format!("{y:04}-{m:02}")
}

pub fn month_of(day: i64) -> u32 {
    civil_from_days(day).1
}

pub const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

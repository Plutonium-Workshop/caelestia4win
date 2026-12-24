//! Date, time and human-readable formatting helpers. Calendar maths is
//! implemented locally so the shell has no locale/time-zone dependency.

use crate::models::CalendarEvent;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    /// 1 = Monday .. 7 = Sunday (ISO).
    pub weekday: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

pub const MONTHS: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
pub const WEEKDAYS_LONG: [&str; 7] = [
    "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday",
];
pub const WEEKDAYS_SHORT: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const WEEKDAYS_MIN: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

impl LocalTime {
    pub fn month_name(&self) -> &'static str {
        MONTHS[(self.month.clamp(1, 12) - 1) as usize]
    }
    pub fn weekday_long(&self) -> &'static str {
        WEEKDAYS_LONG[(self.weekday.clamp(1, 7) - 1) as usize]
    }
    pub fn weekday_short(&self) -> &'static str {
        WEEKDAYS_SHORT[(self.weekday.clamp(1, 7) - 1) as usize]
    }
    /// `14:05` or `2:05 PM` depending on `clock_24h`.
    pub fn time_hm(&self, clock_24h: bool) -> String {
        if clock_24h {
            format!("{:02}:{:02}", self.hour, self.minute)
        } else {
            let h = match self.hour % 12 {
                0 => 12,
                h => h,
            };
            format!("{}:{:02} {}", h, self.minute, if self.hour < 12 { "AM" } else { "PM" })
        }
    }
    pub fn time_hms(&self, clock_24h: bool) -> String {
        if clock_24h {
            format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
        } else {
            let h = match self.hour % 12 {
                0 => 12,
                h => h,
            };
            format!("{}:{:02}:{:02} {}", h, self.minute, self.second, if self.hour < 12 { "AM" } else { "PM" })
        }
    }
    pub fn time_hour(&self, clock_24h: bool) -> String {
        if clock_24h {
            format!("{:02}", self.hour)
        } else {
            format!("{}", match self.hour % 12 { 0 => 12, h => h })
        }
    }
    pub fn time_minute(&self) -> String {
        format!("{:02}", self.minute)
    }
    pub fn ampm(&self) -> &'static str {
        if self.hour < 12 { "AM" } else { "PM" }
    }
    pub fn date_long(&self) -> String {
        format!("{}, {} {} {}", self.weekday_long(), self.day, self.month_name(), self.year)
    }
    pub fn date_short(&self) -> String {
        format!("{} {} {}", self.weekday_short(), self.day, self.month_name())
    }
    pub fn date_iso(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    pub fn greeting(&self) -> &'static str {
        match self.hour {
            5..=11 => "Good morning",
            12..=17 => "Good afternoon",
            18..=22 => "Good evening",
            _ => "Good night",
        }
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Day of week for a date, 1 = Monday .. 7 = Sunday. Sakamoto's algorithm.
pub fn weekday_iso(year: i32, month: u32, day: u32) -> u32 {
    const T: [u32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mut y = year;
    if month < 3 {
        y -= 1;
    }
    let w = (y + y / 4 - y / 100 + y / 400 + T[(month.clamp(1, 12) - 1) as usize] as i32 + day as i32).rem_euclid(7);
    // Sakamoto returns 0 = Sunday.
    if w == 0 {
        7
    } else {
        w as u32
    }
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let idx = year * 12 + (month as i32 - 1) + delta;
    (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
}

/// Builds the 6x7 calendar grid. Each cell is `Some(day)` or padding from the
/// adjacent month (negative for previous month, > days_in_month for next).
pub fn month_grid(year: i32, month: u32) -> Vec<Vec<i32>> {
    let dim = days_in_month(year, month) as i32;
    let first_wd = weekday_iso(year, month, 1) as i32; // 1..7
    let (py, pm) = shift_month(year, month, -1);
    let prev_dim = days_in_month(py, pm) as i32;
    let mut cells = Vec::with_capacity(42);
    let offset = first_wd - 1;
    for i in 0..offset {
        // Negative values encode a day in the previous month.
        let prev_day = prev_dim - offset + 1 + i;
        cells.push(-prev_day);
    }
    for d in 1..=dim {
        cells.push(d);
    }
    let mut next = 1;
    while cells.len() < 42 {
        cells.push(dim + next);
        next += 1;
    }
    cells.chunks(7).map(|c| c.to_vec()).collect()
}

pub fn format_bytes(bytes: u64, binary: bool) -> String {
    let base = if binary { 1024.0 } else { 1000.0 };
    let units = if binary { ["B", "KiB", "MiB", "GiB", "TiB"] } else { ["B", "KB", "MB", "GB", "TB"] };
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= base && i < units.len() - 1 {
        v /= base;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", bytes, units[0])
    } else if v >= 100.0 {
        format!("{:.0} {}", v, units[i])
    } else {
        format!("{:.1} {}", v, units[i])
    }
}

pub fn format_rate(bytes_per_sec: f64) -> String {
    format!("{}/s", format_bytes(bytes_per_sec.max(0.0) as u64, true))
}

pub fn format_duration(seconds: u64) -> String {
    let h = seconds / 3600;
    let m = (seconds % 3600) / 60;
    if h > 0 {
        format!("{h}h {m}m")
    } else {
        format!("{m}m")
    }
}

pub fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let mins = (seconds % 3600) / 60;
    if days > 0 {
        format!("{days} day{}, {hours} hour{}", if days == 1 { "" } else { "s" }, if hours == 1 { "" } else { "s" })
    } else if hours > 0 {
        format!("{hours} hour{}, {mins} min", if hours == 1 { "" } else { "s" })
    } else {
        format!("{mins} min")
    }
}

pub fn format_ms(ms: u64) -> String {
    let total = ms / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

pub fn format_time_ago(timestamp_ms: u64, now_ms: u64) -> String {
    let secs = now_ms.saturating_sub(timestamp_ms) / 1000;
    if secs < 45 {
        "now".into()
    } else if secs < 3600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86400 {
        format!("{}h ago", secs / 3600)
    } else {
        format!("{}d ago", secs / 86400)
    }
}

pub fn format_clock_ms(ms: u64) -> String {
    let total = ms / 1000;
    format!("{}:{:02}", total / 60, total % 60)
}

/// WMO weather interpretation codes used by Open-Meteo.
pub fn weather_description(code: u32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 | 77 => "Snow",
        80 | 81 | 82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
}

/// Material Symbols ligature name for a WMO weather code.
pub fn weather_icon(code: u32) -> &'static str {
    match code {
        0 => "clear_day",
        1 | 2 => "partly_cloudy_day",
        3 => "cloud",
        45 | 48 => "foggy",
        51..=57 => "rainy_light",
        61..=67 | 80..=82 => "rainy",
        71..=77 | 85 | 86 => "weather_snowy",
        95..=99 => "thunderstorm",
        _ => "cloud",
    }
}

/// Simple parser for a subset of iCalendar (VEVENT blocks with DTSTART and
/// SUMMARY). Supports all-day and timed events, UTC `Z` timestamps and
/// `VALUE=DATE`; recurrence rules are intentionally ignored.
pub fn parse_ics(text: &str) -> Vec<CalendarEvent> {
    // Unfold RFC 5545 continuation lines.
    let mut unfolded: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some(last) = unfolded.last_mut() {
                last.push_str(&line[1..]);
            }
        } else {
            unfolded.push(line.to_string());
        }
    }
    let mut out = Vec::new();
    let mut in_event = false;
    let mut date = String::new();
    let mut time = String::new();
    let mut summary = String::new();
    let mut location = String::new();
    let unescape = |s: &str| s.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ").replace("\\N", " ").replace("\\\\", "\\");
    for line in unfolded {
        let upper = line.to_uppercase();
        if upper == "BEGIN:VEVENT" {
            in_event = true;
            date.clear();
            time.clear();
            summary.clear();
            location.clear();
            continue;
        }
        if upper == "END:VEVENT" {
            if in_event && !date.is_empty() && !summary.is_empty() {
                out.push(CalendarEvent { date: date.clone(), time: time.clone(), summary: summary.clone(), location: location.clone() });
            }
            in_event = false;
            continue;
        }
        if !in_event {
            continue;
        }
        if let Some(v) = line.strip_prefix("DTSTART") {
            let value = v.split(':').nth(1).unwrap_or("").trim();
            let digits: String = value.chars().filter(|c| c.is_ascii_digit()).take(14).collect();
            if digits.len() >= 8 {
                date = format!("{}-{}-{}", &digits[0..4], &digits[4..6], &digits[6..8]);
            }
            if digits.len() >= 12 && !v.to_uppercase().contains("VALUE=DATE:") {
                time = format!("{}:{}", &digits[8..10], &digits[10..12]);
            }
        } else if let Some(v) = line.strip_prefix("SUMMARY:") {
            summary = unescape(v.trim());
        } else if let Some(v) = line.strip_prefix("SUMMARY;") {
            summary = unescape(v.splitn(2, ':').nth(1).unwrap_or("").trim());
        } else if let Some(v) = line.strip_prefix("LOCATION:") {
            location = unescape(v.trim());
        } else if let Some(v) = line.strip_prefix("LOCATION;") {
            location = unescape(v.splitn(2, ':').nth(1).unwrap_or("").trim());
        }
    }
    out.sort_by(|a, b| (a.date.as_str(), a.time.as_str()).cmp(&(b.date.as_str(), b.time.as_str())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_match_known_dates() {
        assert_eq!(weekday_iso(2025, 11, 22), 6); // Saturday
        assert_eq!(weekday_iso(2026, 12, 24), 4); // Thursday
        assert_eq!(weekday_iso(2024, 2, 29), 4);
    }

    #[test]
    fn calendar_grid_has_six_weeks() {
        let g = month_grid(2025, 11);
        assert_eq!(g.len(), 6);
        assert!(g.iter().all(|w| w.len() == 7));
        assert_eq!(g[0][0], -27);
        assert_eq!(g[0][5], 1);
        assert_eq!(g[4][6], 30);
        assert_eq!(g[5][0], 31);
    }

    #[test]
    fn month_shifting_wraps_years() {
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
    }

    #[test]
    fn parses_ics_events() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261224T093000\r\nSUMMARY:Design review\\, shell\r\nEND:VEVENT\r\nEND:VCALENDAR";
        let events = parse_ics(ics);
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].date, "2026-12-24");
        assert_eq!(events[0].time, "09:30");
        assert_eq!(events[0].summary, "Design review, shell");
    }
}

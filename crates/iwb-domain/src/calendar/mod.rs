use std::collections::BTreeSet;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarketCalendar {
    B3Anbima,
    Nyse,
    Crypto24x7,
    Fx24x5,
}

impl MarketCalendar {
    /// Canonical exchange calendar code matching `exchange_calendars`.
    pub fn code(self) -> &'static str {
        match self {
            Self::B3Anbima => "BVMF",
            Self::Nyse => "XNYS",
            Self::Crypto24x7 => "24/7",
            Self::Fx24x5 => "24/5",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code.trim().to_uppercase().as_str() {
            "BVMF" | "B3" | "B3_ANBIMA" => Some(Self::B3Anbima),
            "XNYS" | "NYSE" => Some(Self::Nyse),
            "24/7" | "CRYPTO" | "CRYPTO24X7" => Some(Self::Crypto24x7),
            "24/5" | "FX" | "FX24X5" => Some(Self::Fx24x5),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum BusinessDayConvention {
    Following,
    Preceding,
    ModifiedFollowing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct HolidayEntry {
    pub date: NaiveDate,
    pub name: String,
    pub calendar: MarketCalendar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct CalendarRangeSummary {
    pub calendar: MarketCalendar,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub business_days: u32,
    pub calendar_days: u32,
}

/// Observed dataset coverage against a canonical exchange calendar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct CalendarCoverage {
    pub name: String,
    pub expected_session_count: usize,
    pub observed_session_count: usize,
    pub coverage_ratio: f64,
    pub missing_session_count: usize,
    pub missing_sessions: Vec<NaiveDate>,
    pub unexpected_session_count: usize,
    pub unexpected_sessions: Vec<NaiveDate>,
}

/// Resolve the exchange calendar from a logical asset identifier.
pub fn calendar_for_asset(asset: &str) -> MarketCalendar {
    let normalized = asset.trim().to_uppercase();
    if normalized.contains("BTC") || normalized.contains("ETH") || normalized.contains("CRYPTO") {
        return MarketCalendar::Crypto24x7;
    }
    if normalized.ends_with("=X") {
        return MarketCalendar::Fx24x5;
    }
    let is_b3_known = matches!(
        normalized.as_str(),
        "B3" | "BOVA11" | "BVSP" | "IBOV" | "SELIC" | "TESOURO" | "^BVSP"
    );
    if normalized.ends_with(".SA") || is_b3_known || is_b3_ticker(&normalized) {
        return MarketCalendar::B3Anbima;
    }
    MarketCalendar::Nyse
}

/// Return the canonical calendar name (`BVMF`, `XNYS`, `24/7`, `24/5`) for an asset.
pub fn calendar_name_for_asset(asset: &str) -> &'static str {
    calendar_for_asset(asset).code()
}

fn is_b3_ticker(symbol: &str) -> bool {
    let bytes = symbol.as_bytes();
    if bytes.len() < 5 || bytes.len() > 8 {
        return false;
    }
    if !bytes.iter().any(|b| b.is_ascii_uppercase()) {
        return false;
    }
    if !bytes
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    {
        return false;
    }
    // Pattern: 4..=6 alphanumerics followed by 1..=2 digits.
    let trailing_digits = bytes
        .iter()
        .rev()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if trailing_digits == 0 {
        return false;
    }
    let prefix_len = bytes.len() - trailing_digits;
    if (4..=6).contains(&prefix_len) && (1..=2).contains(&trailing_digits) {
        return true;
    }
    // Also allow 1 trailing digit when prefix is 4..=6 and contains digits at end
    if trailing_digits > 2 {
        let alt_prefix = bytes.len() - 2;
        if (4..=6).contains(&alt_prefix) {
            return true;
        }
    }
    false
}

/// Compute Easter Sunday (Gregorian calendar) via the Meeus/Jones/Butcher algorithm.
pub fn easter_sunday(year: i32) -> NaiveDate {
    let a = year % 19;
    let b = year / 100;
    let c = year % 100;
    let d = b / 4;
    let e = b % 4;
    let f = (b + 8) / 25;
    let g = (b - f + 1) / 3;
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c / 4;
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l) / 451;
    let month = ((h + l - 7 * m + 114) / 31) as u32;
    let day = (((h + l - 7 * m + 114) % 31) + 1) as u32;
    NaiveDate::from_ymd_opt(year, month, day).expect("valid Easter date")
}

/// Return the list of B3 (BVMF) market holidays for a given year.
pub fn b3_holidays_for_year(year: i32) -> Vec<HolidayEntry> {
    let easter = easter_sunday(year);
    let mut entries = Vec::with_capacity(18);
    let mut push = |date: NaiveDate, name: &str| {
        entries.push(HolidayEntry {
            date,
            name: name.to_string(),
            calendar: MarketCalendar::B3Anbima,
        });
    };

    if let Some(d) = NaiveDate::from_ymd_opt(year, 1, 1) {
        push(d, "Confraternizacao Universal");
    }
    // B3 observed Sao Paulo Anniversary (Jan 25) and Constitutionalist Revolution (Jul 9)
    // through 2021; starting in 2022 B3 stayed open on SP municipal/state holidays.
    if year <= 2021 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, 1, 25) {
            push(d, "Aniversario de Sao Paulo");
        }
    }
    push(easter - Duration::days(48), "Carnaval (Segunda-feira)");
    push(easter - Duration::days(47), "Carnaval (Terca-feira)");
    push(easter - Duration::days(2), "Sexta-feira Santa");
    if let Some(d) = NaiveDate::from_ymd_opt(year, 4, 21) {
        push(d, "Tiradentes");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 5, 1) {
        push(d, "Dia do Trabalho");
    }
    push(easter + Duration::days(60), "Corpus Christi");
    if year <= 2021 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, 7, 9) {
            push(d, "Revolucao Constitucionalista");
        }
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 9, 7) {
        push(d, "Independencia do Brasil");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 10, 12) {
        push(d, "Nossa Senhora Aparecida");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 11, 2) {
        push(d, "Finados");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 11, 15) {
        push(d, "Proclamacao da Republica");
    }
    // Consciencia Negra: observed by B3 through 2021 (SP holiday) and from 2024 onward (national holiday).
    if year <= 2021 || year >= 2024 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, 11, 20) {
            push(d, "Dia da Consciencia Negra");
        }
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 12, 24) {
        push(d, "Vespera de Natal");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 12, 25) {
        push(d, "Natal");
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 12, 31) {
        push(d, "Vespera de Ano Novo");
    }

    entries.sort_by_key(|h| h.date);
    entries
}

fn observed_us_holiday(date: NaiveDate) -> NaiveDate {
    match date.weekday() {
        Weekday::Sat => date - Duration::days(1),
        Weekday::Sun => date + Duration::days(1),
        _ => date,
    }
}

fn nth_weekday_of_month(year: i32, month: u32, weekday: Weekday, n: u32) -> NaiveDate {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid first of month");
    let offset = (weekday.num_days_from_monday() as i64
        - first.weekday().num_days_from_monday() as i64)
        .rem_euclid(7);
    first + Duration::days(offset + ((n - 1) as i64) * 7)
}

fn last_weekday_of_month(year: i32, month: u32, weekday: Weekday) -> NaiveDate {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1).expect("valid date")
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1).expect("valid date")
    };
    let last = next_month - Duration::days(1);
    let offset = (last.weekday().num_days_from_monday() as i64
        - weekday.num_days_from_monday() as i64)
        .rem_euclid(7);
    last - Duration::days(offset)
}

/// Return the list of NYSE (XNYS) market holidays for a given year.
pub fn nyse_holidays_for_year(year: i32) -> Vec<HolidayEntry> {
    let easter = easter_sunday(year);
    let mut entries = Vec::with_capacity(11);
    let mut push = |date: NaiveDate, name: &str| {
        entries.push(HolidayEntry {
            date,
            name: name.to_string(),
            calendar: MarketCalendar::Nyse,
        });
    };

    if let Some(d) = NaiveDate::from_ymd_opt(year, 1, 1) {
        let obs = observed_us_holiday(d);
        if obs.year() == year {
            push(obs, "New Year's Day");
        }
    }
    // Also check if next year's Jan 1 is observed on Dec 31 of this year
    if let Some(next_ny) = NaiveDate::from_ymd_opt(year + 1, 1, 1) {
        let obs = observed_us_holiday(next_ny);
        if obs.year() == year {
            push(obs, "New Year's Day (Observed)");
        }
    }
    push(
        nth_weekday_of_month(year, 1, Weekday::Mon, 3),
        "Martin Luther King Jr. Day",
    );
    push(
        nth_weekday_of_month(year, 2, Weekday::Mon, 3),
        "Washington's Birthday",
    );
    push(easter - Duration::days(2), "Good Friday");
    push(
        last_weekday_of_month(year, 5, Weekday::Mon),
        "Memorial Day",
    );
    if year >= 2022 {
        if let Some(d) = NaiveDate::from_ymd_opt(year, 6, 19) {
            push(observed_us_holiday(d), "Juneteenth National Independence Day");
        }
    }
    if let Some(d) = NaiveDate::from_ymd_opt(year, 7, 4) {
        push(observed_us_holiday(d), "Independence Day");
    }
    push(
        nth_weekday_of_month(year, 9, Weekday::Mon, 1),
        "Labor Day",
    );
    push(
        nth_weekday_of_month(year, 11, Weekday::Thu, 4),
        "Thanksgiving Day",
    );
    if let Some(d) = NaiveDate::from_ymd_opt(year, 12, 25) {
        push(observed_us_holiday(d), "Christmas Day");
    }

    entries.sort_by_key(|h| h.date);
    entries
}

/// Check whether `date` is a valid trading session on `calendar`.
pub fn is_session(calendar: MarketCalendar, date: NaiveDate) -> bool {
    match calendar {
        MarketCalendar::Crypto24x7 => true,
        MarketCalendar::Fx24x5 => !matches!(date.weekday(), Weekday::Sat | Weekday::Sun),
        MarketCalendar::B3Anbima => {
            if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
                return false;
            }
            !b3_holidays_for_year(date.year())
                .iter()
                .any(|h| h.date == date)
        }
        MarketCalendar::Nyse => {
            if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
                return false;
            }
            !nyse_holidays_for_year(date.year())
                .iter()
                .any(|h| h.date == date)
        }
    }
}

/// Return all canonical sessions in the inclusive range `[start, end]`.
pub fn market_sessions(calendar: MarketCalendar, start: NaiveDate, end: NaiveDate) -> Vec<NaiveDate> {
    if end < start {
        return Vec::new();
    }
    let holidays: BTreeSet<NaiveDate> = match calendar {
        MarketCalendar::B3Anbima => (start.year()..=end.year())
            .flat_map(|y| b3_holidays_for_year(y).into_iter().map(|h| h.date))
            .collect(),
        MarketCalendar::Nyse => (start.year()..=end.year())
            .flat_map(|y| nyse_holidays_for_year(y).into_iter().map(|h| h.date))
            .collect(),
        MarketCalendar::Crypto24x7 | MarketCalendar::Fx24x5 => BTreeSet::new(),
    };

    let mut sessions = Vec::new();
    let mut current = start;
    while current <= end {
        let valid = match calendar {
            MarketCalendar::Crypto24x7 => true,
            MarketCalendar::Fx24x5 => !matches!(current.weekday(), Weekday::Sat | Weekday::Sun),
            MarketCalendar::B3Anbima | MarketCalendar::Nyse => {
                !matches!(current.weekday(), Weekday::Sat | Weekday::Sun)
                    && !holidays.contains(&current)
            }
        };
        if valid {
            sessions.push(current);
        }
        current += Duration::days(1);
    }
    sessions
}

/// Return actual B3/BVMF sessions for the inclusive period `[start, end]`.
pub fn bvmf_sessions(start: NaiveDate, end: NaiveDate) -> Vec<NaiveDate> {
    market_sessions(MarketCalendar::B3Anbima, start, end)
}

/// Adjust a date to the nearest valid session according to `convention`.
pub fn adjust_business_day(
    calendar: MarketCalendar,
    date: NaiveDate,
    convention: BusinessDayConvention,
) -> NaiveDate {
    if is_session(calendar, date) {
        return date;
    }
    match convention {
        BusinessDayConvention::Following => {
            let mut d = date + Duration::days(1);
            while !is_session(calendar, d) {
                d += Duration::days(1);
            }
            d
        }
        BusinessDayConvention::Preceding => {
            let mut d = date - Duration::days(1);
            while !is_session(calendar, d) {
                d -= Duration::days(1);
            }
            d
        }
        BusinessDayConvention::ModifiedFollowing => {
            let following = adjust_business_day(calendar, date, BusinessDayConvention::Following);
            if following.month() == date.month() {
                following
            } else {
                adjust_business_day(calendar, date, BusinessDayConvention::Preceding)
            }
        }
    }
}

/// Summarize business and calendar day counts for `[start, end]`.
pub fn summarize_calendar_range(
    calendar: MarketCalendar,
    start: NaiveDate,
    end: NaiveDate,
) -> CalendarRangeSummary {
    let business_days = market_sessions(calendar, start, end).len() as u32;
    let calendar_days = if end >= start {
        ((end - start).num_days() + 1) as u32
    } else {
        0
    };
    CalendarRangeSummary {
        calendar,
        start,
        end,
        business_days,
        calendar_days,
    }
}

/// Compare observed trading dates against the canonical exchange calendar for `asset`.
pub fn inspect_calendar_coverage(observed_dates: &[NaiveDate], asset: &str) -> CalendarCoverage {
    let calendar = calendar_for_asset(asset);
    let observed_set: BTreeSet<NaiveDate> = observed_dates.iter().copied().collect();
    if observed_set.is_empty() {
        return CalendarCoverage {
            name: calendar.code().to_string(),
            expected_session_count: 0,
            observed_session_count: 0,
            coverage_ratio: 1.0,
            missing_session_count: 0,
            missing_sessions: Vec::new(),
            unexpected_session_count: 0,
            unexpected_sessions: Vec::new(),
        };
    }

    let first = *observed_set.iter().next().expect("non-empty");
    let last = *observed_set.iter().next_back().expect("non-empty");
    let expected_vec = market_sessions(calendar, first, last);
    let expected_set: BTreeSet<NaiveDate> = expected_vec.iter().copied().collect();

    let missing_sessions: Vec<NaiveDate> = expected_set.difference(&observed_set).copied().collect();
    let unexpected_sessions: Vec<NaiveDate> =
        observed_set.difference(&expected_set).copied().collect();
    let expected_count = expected_set.len();
    let coverage_ratio = if expected_count == 0 {
        1.0
    } else {
        (expected_count - missing_sessions.len()) as f64 / expected_count as f64
    };

    CalendarCoverage {
        name: calendar.code().to_string(),
        expected_session_count: expected_count,
        observed_session_count: observed_set.len(),
        coverage_ratio,
        missing_session_count: missing_sessions.len(),
        missing_sessions,
        unexpected_session_count: unexpected_sessions.len(),
        unexpected_sessions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b3_2021_q1_matches_bvmf_sessions() {
        let start = NaiveDate::from_ymd_opt(2021, 1, 4).unwrap();
        let end = NaiveDate::from_ymd_opt(2021, 3, 31).unwrap();
        let sessions = bvmf_sessions(start, end);
        // Jan 25 (SP anniversary) and Feb 15-16 (Carnaval) must be excluded.
        assert!(!sessions.contains(&NaiveDate::from_ymd_opt(2021, 1, 25).unwrap()));
        assert!(!sessions.contains(&NaiveDate::from_ymd_opt(2021, 2, 15).unwrap()));
        assert!(!sessions.contains(&NaiveDate::from_ymd_opt(2021, 2, 16).unwrap()));
        assert_eq!(sessions.len(), 60);
    }

    #[test]
    fn calendar_routing_and_coverage_diagnostics() {
        assert_eq!(calendar_name_for_asset("PETR4"), "BVMF");
        assert_eq!(calendar_name_for_asset("BOVA11"), "BVMF");
        assert_eq!(calendar_name_for_asset("BTC-BRL"), "24/7");
        assert_eq!(calendar_name_for_asset("USDBRL=X"), "24/5");
        assert_eq!(calendar_name_for_asset("SPY"), "XNYS");

        let start = NaiveDate::from_ymd_opt(2024, 1, 2).unwrap();
        let end = NaiveDate::from_ymd_opt(2024, 1, 10).unwrap();
        let mut sessions = bvmf_sessions(start, end);
        let removed = sessions.remove(2);
        let cov = inspect_calendar_coverage(&sessions, "PETR4");
        assert_eq!(cov.name, "BVMF");
        assert_eq!(cov.missing_session_count, 1);
        assert_eq!(cov.missing_sessions, vec![removed]);
        assert!(cov.coverage_ratio < 1.0 && cov.coverage_ratio > 0.8);
    }
}

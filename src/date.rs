use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A GND date, which may be partial or fuzzy.
///
/// Anything that cannot be parsed with confidence is preserved verbatim in
/// [`GndDate::Text`], so information is never lost.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GndDate {
    Year(i32),
    YearMonth(i32, u8),
    Date(i32, u8, u8),
    /// A date that could not be parsed reliably (`"ca. 1500"`, `"19. Jh."`).
    Text(String),
}

impl GndDate {
    /// Parses a GND date string. This never fails: unparseable input becomes
    /// [`GndDate::Text`].
    #[must_use]
    pub fn parse(value: &str) -> Self {
        let trimmed = value.trim();
        parse_iso(trimmed)
            .or_else(|| parse_dotted(trimmed))
            .unwrap_or_else(|| Self::Text(value.to_owned()))
    }
}

fn parse_iso(value: &str) -> Option<GndDate> {
    let (negative, value) = match value.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let parts: Vec<&str> = value.split('-').collect();
    let year = parse_year(parts.first().copied()?)?;
    let year = if negative { -year } else { year };

    match parts.as_slice() {
        [.., ""] => None,
        [_] => Some(GndDate::Year(year)),
        [_, month] => {
            let month = parse_u8(month)?;
            valid_month(month).then_some(GndDate::YearMonth(year, month))
        }
        [_, month, day] => {
            let month = parse_u8(month)?;
            let day = parse_u8(day)?;
            valid_date(year, month, day).then_some(GndDate::Date(year, month, day))
        }
        _ => None,
    }
}

fn parse_dotted(value: &str) -> Option<GndDate> {
    let parts: Vec<&str> = value.split('.').collect();
    match parts.as_slice() {
        [day, month, year] => {
            let day = parse_u8(day)?;
            let month = parse_u8(month)?;
            let year = parse_year_allow_negative(year)?;
            valid_date(year, month, day).then_some(GndDate::Date(year, month, day))
        }
        [month, year] => {
            let month = parse_u8(month)?;
            let year = parse_year_allow_negative(year)?;
            valid_month(month).then_some(GndDate::YearMonth(year, month))
        }
        _ => None,
    }
}

fn parse_year(value: &str) -> Option<i32> {
    if value.is_empty() || value.len() > 6 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

fn parse_year_allow_negative(value: &str) -> Option<i32> {
    match value.strip_prefix('-') {
        Some(rest) => parse_year(rest).map(|year| -year),
        None => parse_year(value),
    }
}

fn parse_u8(value: &str) -> Option<u8> {
    if value.is_empty() || value.len() > 2 {
        return None;
    }
    value.parse().ok()
}

fn valid_month(month: u8) -> bool {
    (1..=12).contains(&month)
}

fn valid_date(year: i32, month: u8, day: u8) -> bool {
    valid_month(month) && (1..=days_in_month(year, month)).contains(&day)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i32) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

impl fmt::Display for GndDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Year(year) => write!(f, "{year}"),
            Self::YearMonth(year, month) => write!(f, "{}-{month:02}", format_year(*year)),
            Self::Date(year, month, day) => {
                write!(f, "{}-{month:02}-{day:02}", format_year(*year))
            }
            Self::Text(text) => f.write_str(text),
        }
    }
}

fn format_year(year: i32) -> String {
    let sign = if year < 0 { "-" } else { "" };
    format!("{sign}{:04}", year.unsigned_abs())
}

impl Serialize for GndDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for GndDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(Self::parse(&value))
    }
}

impl Serialize for Period {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.raw)
    }
}

impl<'de> Deserialize<'de> for Period {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Ok(Self::parse(value))
    }
}

/// A possibly open date range. `raw` always contains the original string.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub start: Option<GndDate>,
    pub end: Option<GndDate>,
    pub raw: String,
}

impl Period {
    /// Parses a range such as `"1980-2000"`, `"1808-1832"` or
    /// `"07.09.2018-09.09.2018"`. If no reliable split point is found, the
    /// whole string is kept in `raw` and both ends stay `None`.
    #[must_use]
    pub fn parse(value: impl Into<String>) -> Self {
        let raw = value.into();
        if let Some((start, end)) = split_range(&raw) {
            Self {
                start: Some(GndDate::parse(start)),
                end: Some(GndDate::parse(end)),
                raw,
            }
        } else {
            let date = GndDate::parse(&raw);
            let start = (!matches!(date, GndDate::Text(_))).then_some(date);
            Self {
                start,
                end: None,
                raw,
            }
        }
    }
}

fn split_range(value: &str) -> Option<(&str, &str)> {
    for separator in [" - ", "–", "—", "/"] {
        if let Some((start, end)) = value.split_once(separator) {
            let (start, end) = (start.trim(), end.trim());
            if is_date_like(start) && is_date_like(end) {
                return Some((start, end));
            }
        }
    }

    // A plain hyphen may be the range separator, but it also occurs inside
    // ISO dates and as a negative-year sign. Accept the first split where both
    // sides parse as dates.
    value.char_indices().find_map(|(index, c)| {
        if c != '-' {
            return None;
        }
        let start = value[..index].trim();
        let end = value[index + 1..].trim();
        (is_date_like(start) && is_date_like(end)).then_some((start, end))
    })
}

fn is_date_like(value: &str) -> bool {
    !value.is_empty() && !matches!(GndDate::parse(value), GndDate::Text(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_years_and_dates() {
        assert_eq!(GndDate::parse("1974"), GndDate::Year(1974));
        assert_eq!(GndDate::parse("1974-05"), GndDate::YearMonth(1974, 5));
        assert_eq!(GndDate::parse("1974-05-12"), GndDate::Date(1974, 5, 12));
        assert_eq!(GndDate::parse("12.05.1974"), GndDate::Date(1974, 5, 12));
        assert_eq!(GndDate::parse("-0384"), GndDate::Year(-384));
    }

    #[test]
    fn keeps_unparseable_dates() {
        assert_eq!(
            GndDate::parse("ca. 1500"),
            GndDate::Text("ca. 1500".to_owned())
        );
        assert_eq!(
            GndDate::parse("19. Jh."),
            GndDate::Text("19. Jh.".to_owned())
        );
        assert_eq!(
            GndDate::parse("1974-13"),
            GndDate::Text("1974-13".to_owned())
        );
        assert_eq!(
            GndDate::parse("1973-02-29"),
            GndDate::Text("1973-02-29".to_owned())
        );
    }

    #[test]
    fn parses_ranges() {
        let period = Period::parse("1980-2000");
        assert_eq!(period.start, Some(GndDate::Year(1980)));
        assert_eq!(period.end, Some(GndDate::Year(2000)));

        let period = Period::parse("07.09.2018-09.09.2018");
        assert_eq!(period.start, Some(GndDate::Date(2018, 9, 7)));
        assert_eq!(period.end, Some(GndDate::Date(2018, 9, 9)));

        let period = Period::parse("1980-01-01-2000-12-31");
        assert_eq!(period.start, Some(GndDate::Date(1980, 1, 1)));
        assert_eq!(period.end, Some(GndDate::Date(2000, 12, 31)));

        let period = Period::parse("1980");
        assert_eq!(period.start, Some(GndDate::Year(1980)));
        assert_eq!(period.end, None);
        assert_eq!(period.raw, "1980");

        let period = Period::parse("19. Jh.");
        assert_eq!(period.start, None);
        assert_eq!(period.end, None);
        assert_eq!(period.raw, "19. Jh.");
    }

    #[test]
    fn round_trips_through_serde() {
        for date in [
            GndDate::Year(1974),
            GndDate::YearMonth(1974, 5),
            GndDate::Date(1974, 5, 12),
            GndDate::Text("ca. 1500".to_owned()),
        ] {
            let json = serde_json::to_string(&date).unwrap();
            let back: GndDate = serde_json::from_str(&json).unwrap();
            assert_eq!(back, date, "round trip failed for {json}");
        }

        let period = Period::parse("1980-2000");
        let json = serde_json::to_string(&period).unwrap();
        let back: Period = serde_json::from_str(&json).unwrap();
        assert_eq!(back, period);
    }

    #[test]
    fn parses_dotted_month_and_negative_dotted_year() {
        assert_eq!(GndDate::parse("05.1974"), GndDate::YearMonth(1974, 5));
        assert_eq!(GndDate::parse("12.05.-0384"), GndDate::Date(-384, 5, 12));
        assert_eq!(GndDate::parse("05.-0384"), GndDate::YearMonth(-384, 5));
    }

    #[test]
    fn rejects_incomplete_and_invalid_dates() {
        for value in [
            "1974-",
            "1974-05-",
            "1974-00",
            "1974-05-32",
            "1900-02-29",
            "13.1974",
            "12.13.1974",
        ] {
            assert_eq!(
                GndDate::parse(value),
                GndDate::Text(value.to_owned()),
                "unexpected parse for {value}"
            );
        }
        assert_eq!(GndDate::parse("2000-02-29"), GndDate::Date(2000, 2, 29));
    }

    #[test]
    fn parses_alternative_range_separators() {
        for raw in ["1980 - 2000", "1980–2000", "1980—2000", "1980/2000"] {
            let period = Period::parse(raw);
            assert_eq!(period.start, Some(GndDate::Year(1980)), "start of {raw}");
            assert_eq!(period.end, Some(GndDate::Year(2000)), "end of {raw}");
            assert_eq!(period.raw, raw);
        }
    }

    #[test]
    fn keeps_ranges_with_unparseable_endpoints_raw() {
        for raw in ["1980 - ca.", "ca. - 2000"] {
            let period = Period::parse(raw);
            assert_eq!(period.start, None);
            assert_eq!(period.end, None);
            assert_eq!(period.raw, raw);
        }
    }

    #[test]
    fn displays_negative_years_consistently() {
        assert_eq!(GndDate::Year(-384).to_string(), "-384");
        assert_eq!(GndDate::YearMonth(-384, 5).to_string(), "-0384-05");
        assert_eq!(GndDate::Date(-384, 5, 12).to_string(), "-0384-05-12");
    }
}

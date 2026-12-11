use chrono::{Datelike, Duration, NaiveDate};

pub fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Duration::days(d.weekday().num_days_from_monday() as i64)
}

/// Week 1 / week 2 of a date, given the Monday of any week-1 week.
pub fn week_of(d: NaiveDate, week1_monday: NaiveDate) -> u8 {
    let weeks = (monday_of(d) - monday_of(week1_monday)).num_days().div_euclid(7);
    if weeks.rem_euclid(2) == 0 { 1 } else { 2 }
}

/// Anchor from the API's `currentWeek` for `today`.
pub fn week1_monday_from_current(today: NaiveDate, current_week: u8) -> NaiveDate {
    let m = monday_of(today);
    if current_week == 2 { m - Duration::days(7) } else { m }
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        parse_date(s).unwrap()
    }

    #[test]
    fn parity_from_known_anchor() {
        let a = d("2026-09-14"); // week 1 per the API's dates
        assert_eq!(week_of(d("2026-09-14"), a), 1);
        assert_eq!(week_of(d("2026-09-20"), a), 1); // Sunday of the same week
        assert_eq!(week_of(d("2026-09-21"), a), 2);
        assert_eq!(week_of(d("2026-12-05"), a), 2); // matches /time/current on that day
        assert_eq!(week_of(d("2026-12-07"), a), 1);
        assert_eq!(week_of(d("2027-01-04"), a), 1); // across New Year: exactly 16 weeks after the anchor
        assert_eq!(week_of(d("2027-01-11"), a), 2);
        assert_eq!(week_of(d("2026-03-30"), a), week_of(d("2026-03-23"), a) % 2 + 1); // across DST, before anchor
    }

    #[test]
    fn anchor_from_current_week() {
        let sat = d("2026-12-05");
        assert_eq!(week1_monday_from_current(sat, 2), d("2026-11-23"));
        assert_eq!(week1_monday_from_current(sat, 1), d("2026-11-30"));
        assert_eq!(week_of(sat, week1_monday_from_current(sat, 2)), 2);
        assert_eq!(week_of(sat, week1_monday_from_current(sat, 1)), 1);
    }
}

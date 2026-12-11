//! «Now» for the app's logic (today, the week, the session, reminders). In a debug build it can be
//! moved to another day for checking by hand: `KPIHUB_FAKE_TODAY=YYYY-MM-DD` (see
//! `docs/semesters.md`, «Симуляція»). A release build always uses the real clock: the override is
//! not even compiled there. Timestamps of records (`created_at`, backups) stay real.

use chrono::{DateTime, Utc};

pub fn now() -> DateTime<Utc> {
    #[cfg(debug_assertions)]
    if let Some(shift) = fake::shift() {
        return Utc::now() + shift;
    }
    Utc::now()
}

#[cfg(debug_assertions)]
pub mod fake {
    use chrono::{Duration, NaiveDate, Utc};
    use std::sync::OnceLock;

    /// The fake day, if `KPIHUB_FAKE_TODAY` holds a date.
    pub fn today() -> Option<NaiveDate> {
        static DAY: OnceLock<Option<NaiveDate>> = OnceLock::new();
        *DAY.get_or_init(|| {
            let raw = std::env::var("KPIHUB_FAKE_TODAY").ok()?;
            match NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d") {
                Ok(d) => {
                    log::warn!("simulation: today is {d}");
                    Some(d)
                }
                Err(_) => {
                    log::error!("KPIHUB_FAKE_TODAY is not YYYY-MM-DD: {raw}");
                    None
                }
            }
        })
    }

    /// Whole days from the real Kyiv date to the fake one: the time of day stays real.
    pub fn shift() -> Option<Duration> {
        let real = crate::schedule::occurrences::kyiv_today(Utc::now());
        today().map(|d| Duration::days((d - real).num_days()))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn without_the_variable_the_clock_is_real() {
        // the tests never set KPIHUB_FAKE_TODAY
        let d = (super::now() - chrono::Utc::now()).num_seconds().abs();
        assert!(d < 5);
    }
}

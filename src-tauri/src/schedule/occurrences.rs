use super::{weeks, DayPlan, Lesson, NowNext, Occurrence, UpcomingDay, PAIR_MINUTES};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Europe::Kyiv;

/// How far ahead to look for the next class (covers holidays and weekends).
const LOOKAHEAD_DAYS: i64 = 14;

pub fn kyiv_today(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&Kyiv).date_naive()
}

/// Does this lesson take place on `date`?
/// Lessons with explicit dates from the API happen only on those dates (labs every other week,
/// end of semester); otherwise the weekday and week parity decide.
pub fn occurs_on(l: &Lesson, date: NaiveDate, week1_monday: Option<NaiveDate>) -> bool {
    if !l.dates.is_empty() {
        let s = date.format("%Y-%m-%d").to_string();
        return l.dates.iter().any(|d| *d == s);
    }
    if date.weekday().number_from_monday() as i64 != l.day {
        return false;
    }
    match week1_monday {
        Some(a) => weeks::week_of(date, a) as i64 == l.week,
        None => false,
    }
}

fn to_utc(date: NaiveDate, hhmm: &str) -> Option<DateTime<Utc>> {
    let t = NaiveTime::parse_from_str(hhmm, "%H:%M").ok()?;
    Kyiv.from_local_datetime(&date.and_time(t)).earliest().map(|d| d.with_timezone(&Utc))
}

fn iso(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// All classes between two Kyiv dates (inclusive), sorted by start time.
pub fn between(lessons: &[Lesson], from: NaiveDate, to: NaiveDate, week1_monday: Option<NaiveDate>) -> Vec<Occurrence> {
    let mut out = vec![];
    let mut d = from;
    while d <= to {
        for l in lessons.iter().filter(|l| occurs_on(l, d, week1_monday)) {
            if let Some(start) = to_utc(d, &l.start) {
                out.push(Occurrence {
                    lesson: l.clone(),
                    date: d.format("%Y-%m-%d").to_string(),
                    starts_at: iso(start),
                    ends_at: iso(start + Duration::minutes(PAIR_MINUTES)),
                });
            }
        }
        d += Duration::days(1);
    }
    out.sort_by(|a, b| a.starts_at.cmp(&b.starts_at).then(a.lesson.id.cmp(&b.lesson.id)));
    out
}

pub fn now_next(lessons: &[Lesson], now: DateTime<Utc>, week1_monday: Option<NaiveDate>) -> NowNext {
    let today = kyiv_today(now);
    let occ = between(lessons, today, today + Duration::days(LOOKAHEAD_DAYS), week1_monday);
    let now_s = iso(now);
    let current = occ.iter().find(|o| o.starts_at <= now_s && now_s < o.ends_at).cloned();
    let next = occ.iter().find(|o| o.starts_at > now_s).cloned();
    let today_s = today.format("%Y-%m-%d").to_string();
    let today_list = occ.into_iter().filter(|o| o.date == today_s).collect();
    NowNext { current, next, today: today_list }
}

/// Plan for the «Сьогодні» screen: the classes still to come today, otherwise the nearest day with
/// classes (tomorrow, or later when tomorrow is free). Week parity and explicit dates come from
/// `occurs_on`, so it matches the «Розклад» page.
pub fn day_plan(lessons: &[Lesson], now: DateTime<Utc>, week1_monday: Option<NaiveDate>) -> DayPlan {
    let today = kyiv_today(now);
    let occ = between(lessons, today, today + Duration::days(LOOKAHEAD_DAYS), week1_monday);
    let now_s = iso(now);
    let today_s = today.format("%Y-%m-%d").to_string();

    // finished classes are not shown; the one in progress stays
    let mut left: Vec<Occurrence> = occ.iter().filter(|o| o.date == today_s && o.ends_at > now_s).cloned().collect();
    if !left.is_empty() {
        let card = left.remove(0);
        let ongoing = card.starts_at <= now_s;
        return DayPlan { card: Some(card), ongoing, rest: left, day: None };
    }

    let day = occ.iter().find(|o| o.date > today_s).map(|first| {
        let items: Vec<Occurrence> = occ.iter().filter(|o| o.date == first.date).cloned().collect();
        let date = weeks::parse_date(&first.date).unwrap_or(today);
        UpcomingDay { date: first.date.clone(), days_ahead: (date - today).num_days(), items }
    });
    DayPlan { card: None, ongoing: false, rest: vec![], day }
}

#[cfg(test)]
pub fn lesson(id: i64, week: i64, day: i64, start: &str, name: &str, dates: &[&str]) -> Lesson {
    Lesson {
        id,
        source: "kpi".into(),
        week,
        day,
        start: start.into(),
        name: name.into(),
        kind: "lec".into(),
        lecturer: None,
        location: None,
        dates: dates.iter().map(|s| s.to_string()).collect(),
        lesson_key: format!("{name}|lec|"),
        room: None,
        url: None,
        subject_id: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> NaiveDate {
        weeks::parse_date(s).unwrap()
    }
    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }
    const A: &str = "2026-09-14"; // week-1 Monday

    #[test]
    fn dates_win_over_parity() {
        let a = Some(d(A));
        // Week-1 Monday lab that only happens on listed dates.
        let lab = lesson(1, 1, 1, "08:30", "Лаба", &["2026-12-07"]);
        assert!(occurs_on(&lab, d("2026-12-07"), a));
        assert!(!occurs_on(&lab, d("2026-12-21"), a)); // also week-1 Monday, but not listed
        // No dates: parity + weekday.
        let lec = lesson(2, 1, 1, "08:30", "Лекція", &[]);
        assert!(occurs_on(&lec, d("2026-12-07"), a));
        assert!(!occurs_on(&lec, d("2026-11-30"), a)); // week 2
        assert!(!occurs_on(&lec, d("2026-12-08"), a)); // Tuesday
        assert!(!occurs_on(&lec, d("2026-12-07"), None)); // unknown parity
    }

    #[test]
    fn kyiv_time_to_utc_winter_and_summer() {
        let ls = [lesson(1, 1, 1, "08:30", "X", &[])];
        let w = between(&ls, d("2026-12-07"), d("2026-12-07"), Some(d(A)));
        assert_eq!((w[0].starts_at.as_str(), w[0].ends_at.as_str()), ("2026-12-07T06:30:00Z", "2026-12-07T08:05:00Z"));
        let s = between(&ls, d("2026-09-14"), d("2026-09-14"), Some(d(A)));
        assert_eq!(s[0].starts_at, "2026-09-14T05:30:00Z");
    }

    fn week() -> Vec<Lesson> {
        vec![
            lesson(1, 1, 1, "08:30", "Пн1", &[]),
            lesson(2, 1, 1, "12:20", "Пн3", &[]),
            lesson(3, 2, 6, "10:25", "Сб2 (тиждень 2)", &[]),
        ]
    }

    #[test]
    fn current_and_next() {
        let a = Some(d(A));
        // Monday 07.12 (week 1), 09:00 Kyiv = 07:00Z → first pair is on
        let n = now_next(&week(), at("2026-12-07T07:00:00Z"), a);
        assert_eq!(n.current.as_ref().unwrap().lesson.name, "Пн1");
        assert_eq!(n.next.as_ref().unwrap().lesson.name, "Пн3");
        assert_eq!(n.today.len(), 2);

        // Between pairs
        let n = now_next(&week(), at("2026-12-07T09:00:00Z"), a);
        assert!(n.current.is_none());
        assert_eq!(n.next.unwrap().lesson.name, "Пн3");

        // Evening → next week's Saturday (week 2) is the next class
        let n = now_next(&week(), at("2026-12-07T18:00:00Z"), a);
        assert_eq!(n.next.as_ref().unwrap().lesson.name, "Сб2 (тиждень 2)");
        assert_eq!(n.next.unwrap().date, "2026-12-19");
    }

    #[test]
    fn saturday_to_monday() {
        // Sat 05.12 is week 2: Saturday pair 10:25, then Monday 07.12 (week 1)
        let n = now_next(&week(), at("2026-12-05T12:00:00Z"), Some(d(A)));
        assert!(n.current.is_none());
        let next = n.next.unwrap();
        assert_eq!((next.lesson.name.as_str(), next.date.as_str()), ("Пн1", "2026-12-07"));
        assert_eq!(n.today.len(), 1); // the Saturday pair already happened today
    }

    fn names(v: &[Occurrence]) -> Vec<&str> {
        v.iter().map(|o| o.lesson.name.as_str()).collect()
    }

    /// Week 1: Mon 08:30 + 12:20, Tue 08:30 + 10:25; week 2: Mon 08:30.
    fn plan_lessons() -> Vec<Lesson> {
        vec![
            lesson(1, 1, 1, "08:30", "Пн1", &[]),
            lesson(2, 1, 1, "12:20", "Пн3", &[]),
            lesson(3, 1, 2, "10:25", "Вт2", &[]),
            lesson(4, 1, 2, "08:30", "Вт1", &[]),
            lesson(5, 2, 1, "08:30", "Пн1 (тиждень 2)", &[]),
        ]
    }

    #[test]
    fn plan_with_classes_left_today() {
        // Mon 07.12 (week 1), 09:00 Kyiv: the first class is on, the third is still ahead
        let p = day_plan(&plan_lessons(), at("2026-12-07T07:00:00Z"), Some(d(A)));
        assert!(p.ongoing);
        assert_eq!(p.card.as_ref().unwrap().lesson.name, "Пн1");
        assert_eq!(names(&p.rest), ["Пн3"]);
        assert!(p.day.is_none());

        // between the classes: the card is the next one, the finished one is gone
        let p = day_plan(&plan_lessons(), at("2026-12-07T09:00:00Z"), Some(d(A)));
        assert!(!p.ongoing);
        assert_eq!(p.card.as_ref().unwrap().lesson.name, "Пн3");
        assert!(p.rest.is_empty() && p.day.is_none());

        // before the first class everything is ahead
        let p = day_plan(&plan_lessons(), at("2026-12-07T04:00:00Z"), Some(d(A)));
        assert_eq!((p.card.as_ref().unwrap().lesson.name.as_str(), p.ongoing), ("Пн1", false));
        assert_eq!(names(&p.rest), ["Пн3"]);
    }

    #[test]
    fn the_last_class_stays_until_it_ends() {
        // Пн3 starts 12:20 Kyiv = 10:20Z and ends 13:55 Kyiv = 11:55Z
        let p = day_plan(&plan_lessons(), at("2026-12-07T11:54:00Z"), Some(d(A)));
        assert_eq!((p.card.unwrap().lesson.name.as_str(), p.ongoing), ("Пн3", true));
        let p = day_plan(&plan_lessons(), at("2026-12-07T11:55:00Z"), Some(d(A)));
        assert!(p.card.is_none());
        assert_eq!(p.day.unwrap().date, "2026-12-08");
    }

    #[test]
    fn nothing_left_today_shows_all_of_tomorrow_in_time_order() {
        let p = day_plan(&plan_lessons(), at("2026-12-07T18:00:00Z"), Some(d(A)));
        assert!(p.card.is_none() && p.rest.is_empty());
        let day = p.day.unwrap();
        assert_eq!((day.date.as_str(), day.days_ahead), ("2026-12-08", 1));
        assert_eq!(names(&day.items), ["Вт1", "Вт2"]);
    }

    #[test]
    fn no_classes_today_at_all_also_shows_tomorrow() {
        // Sun 06.12 is a free day (week 2); Monday 07.12 starts week 1
        let p = day_plan(&plan_lessons(), at("2026-12-06T09:00:00Z"), Some(d(A)));
        let day = p.day.unwrap();
        assert_eq!((day.date.as_str(), day.days_ahead), ("2026-12-07", 1));
        assert_eq!(names(&day.items), ["Пн1", "Пн3"]);
    }

    #[test]
    fn free_tomorrow_finds_the_nearest_day_with_classes() {
        // Fri 11.12 evening, week 1: Sat and Sun are free, Monday 14.12 is week 2
        let p = day_plan(&plan_lessons(), at("2026-12-11T18:00:00Z"), Some(d(A)));
        let day = p.day.unwrap();
        assert_eq!((day.date.as_str(), day.days_ahead), ("2026-12-14", 3));
        assert_eq!(names(&day.items), ["Пн1 (тиждень 2)"]);

        // Wed 09.12: tomorrow is free (nothing on Thursday), the next day with classes is Monday 14.12
        let p = day_plan(&plan_lessons(), at("2026-12-09T09:00:00Z"), Some(d(A)));
        assert_eq!(p.day.unwrap().days_ahead, 5);
    }

    #[test]
    fn week_boundary_switches_parity() {
        let a = Some(d(A));
        // Sunday 06.12 is week 2 → tomorrow Monday 07.12 is week 1: its classes, not the week-2 one
        let p = day_plan(&plan_lessons(), at("2026-12-06T18:00:00Z"), a);
        assert_eq!(names(&p.day.unwrap().items), ["Пн1", "Пн3"]);
        // Sunday 13.12 is week 1 → Monday 14.12 is week 2
        let p = day_plan(&plan_lessons(), at("2026-12-13T18:00:00Z"), a);
        assert_eq!(names(&p.day.unwrap().items), ["Пн1 (тиждень 2)"]);
        // the Kyiv date decides, not UTC: 23:30 Kyiv on Sunday 06.12 is 21:30Z, still Sunday
        let p = day_plan(&plan_lessons(), at("2026-12-06T21:30:00Z"), a);
        assert_eq!(p.day.unwrap().days_ahead, 1);
        // 00:30 Kyiv on Monday is 22:30Z on Sunday: it is already Monday, the day's classes are today's
        let p = day_plan(&plan_lessons(), at("2026-12-06T22:30:00Z"), a);
        assert_eq!(p.card.unwrap().lesson.name, "Пн1");
    }

    #[test]
    fn explicit_dates_and_unknown_parity() {
        // a lab that happens only on 08.12; the parity anchor is unknown
        let ls = [lesson(1, 1, 2, "10:25", "Лаба", &["2026-12-08"])];
        let p = day_plan(&ls, at("2026-12-07T18:00:00Z"), None);
        assert_eq!(names(&p.day.unwrap().items), ["Лаба"]);
        // without dates and without an anchor nothing can be placed
        let p = day_plan(&plan_lessons(), at("2026-12-07T18:00:00Z"), None);
        assert!(p.card.is_none() && p.day.is_none());
    }

    #[test]
    fn nothing_within_two_weeks_gives_an_empty_plan() {
        let ls = [lesson(1, 1, 1, "08:30", "Лаба", &["2027-03-01"])];
        let p = day_plan(&ls, at("2026-12-07T18:00:00Z"), Some(d(A)));
        assert!(p.card.is_none() && p.rest.is_empty() && p.day.is_none());
    }
}

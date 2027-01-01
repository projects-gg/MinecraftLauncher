use jiff::civil::{Date, DateTime, date};
use jiff::tz::{TimeZone, offset};

use super::*;
use crate::model::SeasonRule;

/// A moment in Turkey (UTC+3 all year).
fn at(text: &str) -> Zoned {
    let local: DateTime = text.parse().unwrap();
    local.to_zoned(TimeZone::fixed(offset(3))).unwrap()
}

/// The moment a local day begins in Turkey.
fn midnight_of(day: &str) -> Timestamp {
    at(&format!("{day}T00:00")).timestamp()
}

fn calendar() -> SeasonCalendar {
    SeasonCalendar::default()
}

fn themed(calendar: SeasonCalendar) -> Theme {
    Theme {
        calendar: Some(calendar),
        ..Theme::default()
    }
}

fn look(calendar: &SeasonCalendar, moment: &str) -> Season {
    calendar.season_at(&at(moment)).season
}

fn range(from: &str, to: &str) -> SeasonRule {
    SeasonRule {
        from: Some(from.into()),
        to: Some(to.into()),
        ..SeasonRule::default()
    }
}

fn off() -> SeasonRule {
    SeasonRule {
        off: true,
        ..SeasonRule::default()
    }
}

/// The look on a day and the day it next changes, as an open launcher's timer sees it.
fn day_and_change(calendar: &SeasonCalendar, day: &str) -> (Season, Option<String>) {
    let now = calendar.season_at(&at(&format!("{day}T12:00")));
    let change = now
        .until
        .map(|t| t.to_zoned(TimeZone::fixed(offset(3))).date().to_string());
    (now.season, change)
}

#[test]
fn without_a_calendar_the_season_is_a_fixed_pick() {
    let theme = Theme {
        season: Season::Winter,
        ..Theme::default()
    };
    let now = theme.season_at(&at("2026-07-01T12:00"));
    assert_eq!(now.season, Season::Winter);
    assert_eq!(now.until, None);
    let outlook = theme.season_outlook(&at("2026-07-01T12:00"));
    assert!(!outlook.automatic && outlook.picked && outlook.next.is_none());
}

#[test]
fn automatic_dates_and_the_next_change() {
    let calendar = calendar();
    // Halloween: 20 October - 2 November.
    let now = calendar.season_at(&at("2026-10-25T15:00"));
    assert_eq!(now.season, Season::Halloween);
    assert_eq!(now.until, Some(midnight_of("2026-11-03")));
    assert_eq!(look(&calendar, "2026-10-19T23:59"), Season::None);
    assert_eq!(look(&calendar, "2026-10-20T00:00"), Season::Halloween);
    // Nothing until winter.
    let quiet = calendar.season_at(&at("2026-11-05T09:00"));
    assert_eq!(quiet.season, Season::None);
    assert_eq!(quiet.until, Some(midnight_of("2026-12-15")));
    // Winter crosses the new year: 15 December - 6 January.
    let winter = calendar.season_at(&at("2027-01-03T20:00"));
    assert_eq!(winter.season, Season::Winter);
    assert_eq!(winter.until, Some(midnight_of("2027-01-07")));
    assert_eq!(look(&calendar, "2026-12-31T23:00"), Season::Winter);
    assert_eq!(look(&calendar, "2027-01-07T00:00"), Season::None);
    // Ramazan Bayramı 2026 (20-22 March): from two days before the eve through its last day, over
    // the last days of Ramazan.
    assert_eq!(look(&calendar, "2026-03-16T12:00"), Season::Ramadan);
    let feast = calendar.season_at(&at("2026-03-17T00:00"));
    assert_eq!(feast.season, Season::Holiday);
    assert_eq!(feast.until, Some(midnight_of("2026-03-23")));
    // Kurban Bayramı 2026 (27-30 May).
    assert_eq!(look(&calendar, "2026-05-24T08:00"), Season::Holiday);
    assert_eq!(look(&calendar, "2026-05-30T23:00"), Season::Holiday);
    assert_eq!(look(&calendar, "2026-05-31T00:00"), Season::None);
    // `event` has no automatic dates.
    assert!(
        calendar
            .spans(2026..=2026)
            .iter()
            .all(|span| span.occasion != Occasion::Event)
    );
}

#[test]
fn a_studio_range_repeats_every_year() {
    // Without Ramazan, which comes to these months in 2036 and to February in 2027.
    let calendar = SeasonCalendar {
        halloween: range("10-10", "11-09"),
        ramadan: off(),
        ..calendar()
    };
    // Years whose feasts stay clear of October and early November.
    for year in [2026, 2031, 2036] {
        assert_eq!(
            look(&calendar, &format!("{year}-10-09T23:00")),
            Season::None
        );
        assert_eq!(
            look(&calendar, &format!("{year}-10-10T00:00")),
            Season::Halloween
        );
        assert_eq!(
            look(&calendar, &format!("{year}-11-09T23:59")),
            Season::Halloween
        );
        assert_eq!(
            look(&calendar, &format!("{year}-11-10T00:00")),
            Season::None
        );
    }
    // A one-day range and one that crosses the new year.
    let calendar = SeasonCalendar {
        event: range("06-15", "06-15"),
        winter: range("12-01", "02-28"),
        ..calendar
    };
    assert_eq!(look(&calendar, "2027-06-15T12:00"), Season::Event);
    assert_eq!(look(&calendar, "2027-06-16T00:00"), Season::None);
    assert_eq!(look(&calendar, "2026-12-01T00:00"), Season::Winter);
    assert_eq!(look(&calendar, "2027-02-28T12:00"), Season::Winter);
    assert_eq!(look(&calendar, "2027-03-01T00:00"), Season::None);
}

#[test]
fn leap_day_ranges_fall_on_the_28th_in_other_years() {
    let calendar = SeasonCalendar {
        event: range("02-29", "03-02"),
        // Ramazan Bayramı 2028 begins on 26 February.
        ramadan_feast: SeasonRule {
            off: true,
            ..SeasonRule::default()
        },
        ..calendar()
    };
    assert_eq!(look(&calendar, "2027-02-28T12:00"), Season::Event);
    assert_eq!(look(&calendar, "2028-02-28T12:00"), Season::None);
    assert_eq!(look(&calendar, "2028-02-29T12:00"), Season::Event);
}

#[test]
fn off_occasions_never_show() {
    let calendar = SeasonCalendar {
        winter: SeasonRule {
            off: true,
            ..SeasonRule::default()
        },
        ramadan_feast: SeasonRule {
            off: true,
            ..SeasonRule::default()
        },
        ..calendar()
    };
    assert_eq!(look(&calendar, "2026-12-31T12:00"), Season::None);
    assert_eq!(look(&calendar, "2026-03-21T12:00"), Season::None);
    assert_eq!(look(&calendar, "2026-05-28T12:00"), Season::Holiday);
    // Off with a range kept: still off.
    let calendar = SeasonCalendar {
        halloween: SeasonRule {
            off: true,
            ..range("10-01", "10-31")
        },
        ..calendar
    };
    assert_eq!(look(&calendar, "2026-10-25T12:00"), Season::None);
}

#[test]
fn a_feast_wins_over_a_fixed_range_and_the_range_comes_back() {
    // Ramazan Bayramı 2033 begins on 23 December, inside winter (15 December - 6 January).
    let calendar = calendar();
    assert_eq!(look(&calendar, "2033-12-19T12:00"), Season::Winter);
    let feast = calendar.season_at(&at("2033-12-20T00:00"));
    assert_eq!(feast.season, Season::Holiday);
    assert_eq!(feast.until, Some(midnight_of("2033-12-26")));
    assert_eq!(look(&calendar, "2033-12-25T23:00"), Season::Holiday);
    assert_eq!(look(&calendar, "2033-12-26T00:00"), Season::Winter);
    let before = calendar.season_at(&at("2033-12-19T12:00"));
    assert_eq!(before.until, Some(midnight_of("2033-12-20")));
}

#[test]
fn the_range_that_started_last_wins_then_event_halloween_winter() {
    let calendar = SeasonCalendar {
        event: range("10-25", "10-27"),
        winter: range("11-01", "02-28"),
        ..calendar()
    };
    assert_eq!(look(&calendar, "2026-10-24T12:00"), Season::Halloween);
    assert_eq!(look(&calendar, "2026-10-26T12:00"), Season::Event);
    assert_eq!(look(&calendar, "2026-10-28T12:00"), Season::Halloween);
    assert_eq!(look(&calendar, "2026-11-01T12:00"), Season::Winter);
    // Same first day: event, then Halloween, then winter.
    let tied = SeasonCalendar {
        event: range("10-20", "10-22"),
        winter: range("10-20", "01-06"),
        ..calendar
    };
    assert_eq!(look(&tied, "2026-10-21T12:00"), Season::Event);
    assert_eq!(look(&tied, "2026-10-23T12:00"), Season::Halloween);
    assert_eq!(look(&tied, "2026-11-03T12:00"), Season::Winter);
}

#[test]
fn a_year_of_automatic_looks() {
    // Every change of 2027 by the dates alone, as a launcher left open all year would show them.
    let calendar = calendar();
    let mut day = "2027-01-01".to_string();
    let mut changes = Vec::new();
    while day.as_str() < "2028-01-01" {
        let (season, change) = day_and_change(&calendar, &day);
        changes.push((day, season));
        day = change.expect("automatic dates always change again");
    }
    let changes: Vec<(&str, Season)> = changes.iter().map(|(d, s)| (d.as_str(), *s)).collect();
    assert_eq!(
        changes,
        [
            ("2027-01-01", Season::Winter),
            ("2027-01-07", Season::None),
            ("2027-02-08", Season::Ramadan),
            ("2027-02-12", Season::Valentine),
            ("2027-02-15", Season::Ramadan),
            // Ramazan Bayramı: 9-11 March.
            ("2027-03-06", Season::Holiday),
            ("2027-03-12", Season::None),
            // Good Friday to Easter Monday.
            ("2027-03-26", Season::Easter),
            ("2027-03-30", Season::None),
            ("2027-04-01", Season::AprilFools),
            ("2027-04-02", Season::None),
            // Kurban Bayramı: 16-19 May.
            ("2027-05-13", Season::Holiday),
            ("2027-05-20", Season::None),
            ("2027-10-20", Season::Halloween),
            ("2027-11-03", Season::None),
            ("2027-12-15", Season::Winter),
        ]
    );
}

#[test]
fn valentines_days_show_inside_ramadan_but_not_over_the_bayram() {
    let calendar = calendar();
    let day = |day: &str| day_and_change(&calendar, day);
    // 2028: Ramazan is 28 January - 25 February.
    assert_eq!(
        day("2028-02-11"),
        (Season::Ramadan, Some("2028-02-12".into()))
    );
    assert_eq!(
        day("2028-02-14"),
        (Season::Valentine, Some("2028-02-15".into()))
    );
    assert_eq!(
        day("2028-02-15"),
        (Season::Ramadan, Some("2028-02-23".into()))
    );
    // 2029: 14 February is the bayram's first day, its look on since the 11th.
    assert_eq!(
        day("2029-02-10"),
        (Season::Ramadan, Some("2029-02-11".into()))
    );
    assert_eq!(
        day("2029-02-14"),
        (Season::Holiday, Some("2029-02-17".into()))
    );
}

#[test]
fn april_fools_day_stands_before_easter_but_not_before_a_bayram() {
    let calendar = calendar();
    let day = |day: &str| day_and_change(&calendar, day);
    // 2029: 1 April is Easter Sunday.
    assert_eq!(
        day("2029-03-30"),
        (Season::Easter, Some("2029-04-01".into()))
    );
    assert_eq!(
        day("2029-04-01"),
        (Season::AprilFools, Some("2029-04-02".into()))
    );
    assert_eq!(
        day("2029-04-02"),
        (Season::Easter, Some("2029-04-03".into()))
    );
    // 2067: it is Good Friday, both begin that day.
    assert_eq!(easter_sunday(2067), Some(date(2067, 4, 3)));
    assert_eq!(
        day("2067-04-01"),
        (Season::AprilFools, Some("2067-04-02".into()))
    );
    // 2031: it is the eve of Kurban Bayramı.
    assert_eq!(
        day("2031-04-01"),
        (Season::Holiday, Some("2031-04-06".into()))
    );
}

#[test]
fn ramadan_over_the_new_year() {
    let calendar = calendar();
    let day = |day: &str| day_and_change(&calendar, day);
    // 2030 has two: 5 January - 3 February and 26 December - 23 January 2031.
    let months: Vec<(Date, Date)> = calendar
        .spans(2030..=2030)
        .into_iter()
        .filter(|span| span.occasion == Occasion::Ramadan)
        .map(|span| (span.first, span.last))
        .collect();
    assert_eq!(
        months,
        [
            (date(2030, 1, 5), date(2030, 2, 3)),
            (date(2030, 12, 26), date(2031, 1, 23)),
        ]
    );
    assert_eq!(
        day("2030-12-25"),
        (Season::Winter, Some("2030-12-26".into()))
    );
    assert_eq!(
        day("2031-01-10"),
        (Season::Ramadan, Some("2031-01-21".into()))
    );
    // 2031: Ramazan and winter both begin on 15 December.
    assert_eq!(
        day("2031-12-15"),
        (Season::Ramadan, Some("2032-01-11".into()))
    );
    // 2032: winter starts inside it.
    assert_eq!(
        day("2032-12-04"),
        (Season::Ramadan, Some("2032-12-15".into()))
    );
}

#[test]
fn a_moving_look_follows_its_margins() {
    let calendar = SeasonCalendar {
        ramadan: SeasonRule {
            days_before: Some(1),
            ..SeasonRule::default()
        },
        easter: SeasonRule {
            days_before: Some(7),
            days_after: Some(1),
            ..SeasonRule::default()
        },
        ..calendar()
    };
    let day = |day: &str| day_and_change(&calendar, day);
    assert_eq!(
        day("2027-02-07"),
        (Season::Ramadan, Some("2027-02-12".into()))
    );
    assert_eq!(
        day("2027-03-21"),
        (Season::Easter, Some("2027-03-31".into()))
    );
}

#[test]
fn a_calendar_from_before_the_new_occasions_gets_them_by_date() {
    // The live config's calendar, and one a Studio before SEASON-2224 wrote.
    for text in [
        "{}",
        r#"{"halloween":{"from":"10-10","to":"11-09"},"ramadanFeast":{"daysBefore":1}}"#,
    ] {
        let calendar: SeasonCalendar = serde_json::from_str(text).unwrap();
        assert!(calendar.problems().is_empty());
        assert_eq!(look(&calendar, "2027-02-13T12:00"), Season::Valentine);
        assert_eq!(look(&calendar, "2027-02-20T12:00"), Season::Ramadan);
        assert_eq!(look(&calendar, "2027-03-28T12:00"), Season::Easter);
        assert_eq!(look(&calendar, "2027-04-01T12:00"), Season::AprilFools);
        // Nothing new is written back.
        assert_eq!(serde_json::to_string(&calendar).unwrap(), text);
    }
    // Studio's words for them.
    let calendar: SeasonCalendar = serde_json::from_str(
        r#"{"pick":"aprilFools","valentine":{"off":true},"ramadan":{"off":true},"aprilFools":{"off":true},"easter":{"daysBefore":0}}"#,
    )
    .unwrap();
    assert_eq!(calendar.pick, Some(Season::AprilFools));
    assert!(calendar.valentine.off && calendar.ramadan.off && calendar.april_fools.off);
    assert_eq!(calendar.easter.days_before, Some(0));
}

#[test]
fn a_manual_pick_wins_while_it_runs() {
    let mut calendar = SeasonCalendar {
        pick: Some(Season::Event),
        pick_from: Some(midnight_of("2026-11-10")),
        pick_until: Some(midnight_of("2026-11-20")),
        ..calendar()
    };
    let before = calendar.season_at(&at("2026-11-05T12:00"));
    assert_eq!(before.season, Season::None);
    assert_eq!(before.until, Some(midnight_of("2026-11-10")));
    let during = calendar.season_at(&at("2026-11-12T12:00"));
    assert_eq!(during.season, Season::Event);
    assert_eq!(during.until, Some(midnight_of("2026-11-20")));
    let after = calendar.season_at(&at("2026-11-21T12:00"));
    assert_eq!(after.season, Season::None);
    assert_eq!(after.until, Some(midnight_of("2026-12-15")));
    // Inside Halloween the pick still wins, and Halloween is back when it ends.
    calendar.pick_from = Some(midnight_of("2026-10-22"));
    calendar.pick_until = Some(midnight_of("2026-10-24"));
    assert_eq!(look(&calendar, "2026-10-23T12:00"), Season::Event);
    assert_eq!(look(&calendar, "2026-10-24T12:00"), Season::Halloween);
    // "none" with no end: no season whatever the dates say.
    let off = SeasonCalendar {
        pick: Some(Season::None),
        ..SeasonCalendar::default()
    };
    let now = off.season_at(&at("2026-10-25T12:00"));
    assert_eq!(
        now,
        SeasonNow {
            season: Season::None,
            until: None
        }
    );
    // A window that ends before it starts is ignored.
    let broken = SeasonCalendar {
        pick: Some(Season::Winter),
        pick_from: Some(midnight_of("2026-11-20")),
        pick_until: Some(midnight_of("2026-11-10")),
        ..SeasonCalendar::default()
    };
    assert_eq!(look(&broken, "2026-11-15T12:00"), Season::None);
}

#[test]
fn a_newer_studios_season_shows_the_default_look() {
    let calendar: SeasonCalendar = serde_json::from_str(r#"{"pick":"spring"}"#).unwrap();
    assert_eq!(look(&calendar, "2026-10-25T12:00"), Season::Unknown);
    let theme: Theme =
        serde_json::from_str(r#"{"season":"aurora","calendar":{"halloween":{"off":true}}}"#)
            .unwrap();
    assert_eq!(theme.season, Season::Unknown);
    assert_eq!(
        theme.season_at(&at("2026-10-25T12:00")).season,
        Season::None
    );
}

#[test]
fn broken_rules_fall_back_to_the_automatic_dates() {
    let calendar = SeasonCalendar {
        halloween: range("13-01", "11-09"),
        ramadan_feast: SeasonRule {
            days_before: Some(31),
            days_after: Some(1),
            ..SeasonRule::default()
        },
        ramadan: off(),
        ..calendar()
    };
    assert_eq!(look(&calendar, "2026-10-15T12:00"), Season::None);
    assert_eq!(look(&calendar, "2026-10-21T12:00"), Season::Halloween);
    // 31 days is too many: the automatic 3 before; the 1 after is kept.
    assert_eq!(look(&calendar, "2026-03-16T12:00"), Season::None);
    assert_eq!(look(&calendar, "2026-03-17T12:00"), Season::Holiday);
    assert_eq!(look(&calendar, "2026-03-23T12:00"), Season::Holiday);
    assert_eq!(look(&calendar, "2026-03-24T12:00"), Season::None);
}

#[test]
fn feast_margins_move_both_ends() {
    let calendar = SeasonCalendar {
        sacrifice_feast: SeasonRule {
            days_before: Some(0),
            days_after: Some(2),
            ..SeasonRule::default()
        },
        ..calendar()
    };
    // Kurban Bayramı 2027: 16-19 May.
    let spans = calendar.spans(2027..=2027);
    let span = spans
        .iter()
        .find(|span| span.occasion == Occasion::SacrificeFeast)
        .unwrap();
    assert_eq!(
        (span.first, span.last),
        (date(2027, 5, 16), date(2027, 5, 21))
    );
}

#[test]
fn what_comes_next_is_also_a_run_that_comes_back() {
    let theme = themed(calendar());
    let next = |day: &str| {
        let outlook = theme.season_outlook(&at(day));
        let next = outlook.next.unwrap();
        (outlook.season, next.occasion, next.first, next.last)
    };
    // 14 February lies over Ramazan, which goes on afterwards until its bayram's days.
    assert_eq!(
        next("2027-02-13T12:00"),
        (
            Season::Valentine,
            Occasion::Ramadan,
            date(2027, 2, 15),
            date(2027, 3, 8)
        )
    );
    assert_eq!(
        next("2027-02-20T12:00"),
        (
            Season::Ramadan,
            Occasion::RamadanFeast,
            date(2027, 3, 6),
            date(2027, 3, 11)
        )
    );
    // The bayram outlasts the month: nothing comes back after it.
    assert_eq!(next("2027-03-07T12:00").1, Occasion::Easter);
    // 1 April on Easter Sunday: Easter Monday is Easter's again.
    assert_eq!(
        next("2029-04-01T12:00"),
        (
            Season::AprilFools,
            Occasion::Easter,
            date(2029, 4, 2),
            date(2029, 4, 2)
        )
    );
}

#[test]
fn studio_sees_now_next_and_the_feasts() {
    let theme = themed(calendar());
    let outlook = theme.season_outlook(&at("2026-11-01T10:00"));
    assert_eq!(outlook.season, Season::Halloween);
    assert!(outlook.automatic && !outlook.picked);
    assert_eq!(outlook.until, Some(midnight_of("2026-11-03")));
    let current = outlook.current.unwrap();
    assert_eq!(
        (current.first, current.last),
        (date(2026, 10, 20), date(2026, 11, 2))
    );
    let next = outlook.next.unwrap();
    assert_eq!(next.occasion, Occasion::Winter);
    assert_eq!(
        (next.first, next.last),
        (date(2026, 12, 15), date(2027, 1, 6))
    );
    let feasts: Vec<(Occasion, Date, Date)> = outlook
        .feasts
        .iter()
        .map(|f| (f.occasion, f.first, f.last))
        .collect();
    assert_eq!(
        feasts,
        [
            (Occasion::Ramadan, date(2026, 2, 19), date(2026, 3, 19)),
            (Occasion::RamadanFeast, date(2026, 3, 20), date(2026, 3, 22)),
            (Occasion::Easter, date(2026, 4, 5), date(2026, 4, 6)),
            (
                Occasion::SacrificeFeast,
                date(2026, 5, 27),
                date(2026, 5, 30)
            ),
            (Occasion::Ramadan, date(2027, 2, 8), date(2027, 3, 8)),
            (Occasion::RamadanFeast, date(2027, 3, 9), date(2027, 3, 11)),
            (Occasion::Easter, date(2027, 3, 28), date(2027, 3, 29)),
            (
                Occasion::SacrificeFeast,
                date(2027, 5, 16),
                date(2027, 5, 19)
            ),
        ]
    );
    // While a pick runs the outlook says so and still knows the dates.
    let picked = themed(SeasonCalendar {
        pick: Some(Season::Event),
        ..calendar()
    });
    let outlook = picked.season_outlook(&at("2026-11-01T10:00"));
    assert_eq!(outlook.season, Season::Event);
    assert!(outlook.picked);
    assert_eq!(outlook.until, None);
    assert_eq!(
        outlook.current.map(|s| s.occasion),
        Some(Occasion::Halloween)
    );
}

#[test]
fn day_numbers_round_trip() {
    for (text, number) in [("2000-01-01", 2_451_545), ("1970-01-01", 2_440_588)] {
        let day: Date = text.parse().unwrap();
        assert_eq!(day_of_date(day), number);
        assert_eq!(date_of_day(number), day);
    }
    let mut day = date(1999, 12, 25);
    for _ in 0..800 {
        let next = add_days(day, 1);
        assert_eq!(next, day.tomorrow().unwrap());
        day = next;
    }
}

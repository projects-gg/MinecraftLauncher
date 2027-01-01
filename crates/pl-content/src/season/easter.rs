//! Western Easter by the Gregorian computus: the Sunday after the Paschal full moon, the first
//! ecclesiastical full moon on or after 21 March.

use jiff::civil::{Date, date};

/// The first Easter of the Gregorian calendar.
const FIRST_YEAR: i16 = 1583;

/// Easter Sunday of `year`; `None` before the Gregorian calendar.
pub fn easter_sunday(year: i16) -> Option<Date> {
    if year < FIRST_YEAR {
        return None;
    }
    let y = i32::from(year);
    let (century, in_century) = (y / 100, y % 100);
    // The year's place in the Moon's 19-year cycle, and with it how many days after 21 March the
    // full moon comes, corrected for the leap days centuries skip and for the Moon's own drift.
    let golden = y % 19;
    let drift = (century - (century + 8) / 25 + 1) / 3;
    let full_moon = (19 * golden + century - century / 4 - drift + 15) % 30;
    // Days from the full moon to the Sunday after it.
    let to_sunday =
        (32 + 2 * (century % 4) + 2 * (in_century / 4) - full_moon - in_century % 4) % 7;
    // The latest full moons are pulled back, so Easter never falls after 25 April.
    let pulled = (golden + 11 * full_moon + 22 * to_sunday) / 451;
    let days = full_moon + to_sunday - 7 * pulled + 114;
    Some(date(year, (days / 31) as i8, (days % 31 + 1) as i8))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Easter Sundays as published, not computed here: Wikipedia, "Easter" (table of dates) and
    /// "List of dates for Easter" (the last and the next year of each date), read 1 January 2027.
    const PUBLISHED: [&str; 21] = [
        "1818-03-22",
        "1913-03-23",
        "1940-03-24",
        "1943-04-25",
        "1989-03-26",
        "2008-03-23",
        "2016-03-27",
        "2018-04-01",
        "2021-04-04",
        "2023-04-09",
        "2026-04-05",
        "2027-03-28",
        "2028-04-16",
        "2029-04-01",
        "2030-04-21",
        "2031-04-13",
        "2032-03-28",
        "2034-04-09",
        "2035-03-25",
        "2038-04-25",
        "2285-03-22",
    ];

    #[test]
    fn easter_matches_the_published_dates() {
        for text in PUBLISHED {
            let day: Date = text.parse().unwrap();
            assert_eq!(easter_sunday(day.year()), Some(day));
        }
        assert_eq!(easter_sunday(1582), None);
    }

    #[test]
    fn easter_is_a_sunday_from_22_march_to_25_april() {
        for year in 1900..=2500 {
            let day = easter_sunday(year).unwrap();
            assert_eq!(day.weekday(), jiff::civil::Weekday::Sunday, "{day}");
            assert!(
                date(year, 3, 22) <= day && day <= date(year, 4, 25),
                "{day}"
            );
        }
    }
}

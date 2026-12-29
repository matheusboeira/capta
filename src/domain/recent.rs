use std::iter;

use super::{
    geometry::Size,
    settings::Moment,
    texts::{DAY, MONTH, Texts},
};

pub const KEPT_AREAS: usize = 10;
pub const KEPT_CAPTURES: usize = 50;
pub const CAPTURES_IN_THE_MENU: usize = 5;
pub const KEPT_RECORDINGS: usize = 10;
pub const RECORDINGS_IN_THE_MENU: usize = 5;

pub fn with_newest<T: PartialEq + Clone>(items: &[T], newest: T, kept: usize) -> Vec<T> {
    let older = items.iter().filter(|item| **item != newest).cloned();

    iter::once(newest.clone()).chain(older).take(kept).collect()
}

pub fn day_and_time_label(saved_at: Moment, now: Moment, texts: &Texts) -> String {
    format!("{}, {}", day_label(saved_at, now, texts), time_label(saved_at))
}

pub fn size_label(size: Size) -> String {
    format!("{} × {}", size.width, size.height)
}

pub fn moment_label(saved_at: Moment, now: Moment, texts: &Texts) -> String {
    match saved_at.is_same_day(now) {
        true => time_label(saved_at),
        false => date_label(saved_at, texts),
    }
}

pub fn day_label(saved_at: Moment, now: Moment, texts: &Texts) -> String {
    match (saved_at.is_same_day(now), saved_at.is_the_day_before(now)) {
        (true, _) => texts.today.into(),
        (_, true) => texts.yesterday.into(),
        _ => date_label(saved_at, texts),
    }
}

pub fn time_label(moment: Moment) -> String {
    format!("{:02}:{:02}", moment.hour, moment.minute)
}

pub fn day_and_year(moment: Moment, texts: &Texts) -> String {
    format!("{}/{}", date_label(moment, texts), moment.year)
}

fn date_label(saved_at: Moment, texts: &Texts) -> String {
    let day = format!("{:02}", saved_at.day);
    let month = format!("{:02}", saved_at.month);

    texts.short_date.replace(DAY, &day).replace(MONTH, &month)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{settings::Language, texts::texts};

    const SAVED_AT: Moment = Moment { year: 2026, month: 3, day: 9, hour: 8, minute: 5, second: 41 };

    fn item(number: i32) -> Size {
        Size { width: number, height: 10 }
    }

    #[test]
    fn the_newest_item_comes_first_and_its_older_copy_leaves() {
        let items = [item(1), item(2), item(3)];

        assert_eq!(with_newest(&items, item(4), KEPT_AREAS), [item(4), item(1), item(2), item(3)]);
        assert_eq!(with_newest(&items, item(2), KEPT_AREAS), [item(2), item(1), item(3)]);
    }

    #[test]
    fn only_the_newest_items_up_to_the_limit_are_kept() {
        let items: Vec<Size> = (1..=KEPT_AREAS as i32).map(item).collect();
        let kept = with_newest(&items, item(0), KEPT_AREAS);

        assert_eq!(kept.len(), KEPT_AREAS);
        assert_eq!(kept.first(), Some(&item(0)));
        assert_eq!(kept.last(), Some(&item(KEPT_AREAS as i32 - 1)));
        assert_eq!(with_newest(&items, item(0), CAPTURES_IN_THE_MENU).len(), CAPTURES_IN_THE_MENU);
    }

    #[test]
    fn a_capture_is_named_by_its_day_and_its_time() {
        let later = Moment { hour: 17, ..SAVED_AT };

        assert_eq!(day_and_time_label(SAVED_AT, later, texts(Language::Portuguese)), "Hoje, 08:05");
        assert_eq!(moment_label(SAVED_AT, later, texts(Language::Portuguese)), "08:05");
    }

    #[test]
    fn a_day_is_named_when_it_is_today_or_yesterday_and_dated_before_that() {
        let texts = texts(Language::Portuguese);
        let seen_on = |day: u16| day_label(SAVED_AT, Moment { day, hour: 1, ..SAVED_AT }, texts);

        assert_eq!([seen_on(9), seen_on(10), seen_on(11)], ["Hoje", "Ontem", "09/03"]);
    }

    #[test]
    fn a_capture_saved_another_day_shows_its_date_in_the_language_order() {
        let next_month = Moment { month: 4, ..SAVED_AT };

        assert_eq!(moment_label(SAVED_AT, next_month, texts(Language::Portuguese)), "09/03");
        assert_eq!(moment_label(SAVED_AT, next_month, texts(Language::English)), "03/09");
    }
}

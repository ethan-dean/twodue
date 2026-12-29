use chrono::{Datelike, Days, Months, NaiveDate};
use todos::model::RecurrenceType;

pub fn occurrences_pure(
    recurrence: RecurrenceType,
    start: NaiveDate,
) -> impl Iterator<Item = NaiveDate> {
    (0_u32..).map_while(move |count| match recurrence {
        RecurrenceType::Daily => start.checked_add_days(Days::new(u64::from(count))),
        RecurrenceType::Weekly => start.checked_add_days(Days::new(u64::from(count) * 7)),
        RecurrenceType::Biweekly => start.checked_add_days(Days::new(u64::from(count) * 14)),
        RecurrenceType::Monthly => start.checked_add_months(Months::new(count)),
        RecurrenceType::Yearly => start.checked_add_months(Months::new(count * 12)),
    })
}

pub fn falls_on_pure(recurrence: RecurrenceType, start: NaiveDate, date: NaiveDate) -> bool {
    occurrences_pure(recurrence, start)
        .take_while(|day| *day <= date)
        .last()
        == Some(date)
}

pub fn weekday_pure(date: NaiveDate) -> i32 {
    i32::try_from(date.weekday().num_days_from_sunday()).expect("a week has 7 days")
}

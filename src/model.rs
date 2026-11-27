use chrono::{DateTime, Datelike, Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// The repeating day Meralco reads the meter, plus the last bill before this log.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub cutoff_day: u8,
    pub baseline_kwh: f64,
    pub baseline_on: String,
    pub updated_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SettingsInput {
    pub cutoff_day: u8,
    pub baseline_kwh: f64,
    pub baseline_on: String,
}

/// One saved look at the meter.
/// `recorded_at` is local noon on the day the meter was read.
/// `saved_at` is when the save button was pressed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub id: i64,
    pub meter_kwh: f64,
    pub people: i64,
    pub recorded_at: i64,
    pub saved_at: i64,
    pub updated_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReadingInput {
    pub meter_kwh: f64,
    pub people: i64,
    pub reading_on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReadingEdit {
    pub id: i64,
    pub meter_kwh: f64,
    pub people: i64,
    pub reading_on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub settings: Option<Settings>,
    pub readings: Vec<Reading>,
    pub storage_note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReadingRow {
    pub reading: Reading,
    pub previous_kwh: f64,
    pub consumed_kwh: f64,
    pub previous_at: Option<i64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DayGroup {
    pub day: NaiveDate,
    pub rows: Vec<ReadingRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PeriodSummary {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub next_cutoff: NaiveDate,
    pub anchor_kwh: f64,
    pub latest_kwh: Option<f64>,
    pub total_kwh: f64,
    pub readings_in_period: usize,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn parse_meter(raw: &str) -> std::result::Result<f64, String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| *ch != ',' && !ch.is_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Err("Enter the meter reading.".into());
    }
    let value: f64 = cleaned
        .parse()
        .map_err(|_| "Enter the meter reading as a number, like 10000 or 10000.5.".to_string())?;
    validate_meter(round_kwh(value))
}

pub fn parse_people(raw: &str) -> std::result::Result<i64, String> {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        return Err("Enter how many people were home.".into());
    }
    let people: i64 = cleaned
        .parse()
        .map_err(|_| "Enter the number of people as a whole number.".to_string())?;
    validate_people(people)?;
    Ok(people)
}

pub fn parse_cutoff(raw: &str) -> std::result::Result<u8, String> {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        return Err("Enter the cutoff day.".into());
    }
    let day: u8 = cleaned
        .parse()
        .map_err(|_| "Cutoff day has to be a whole number from 1 to 31.".to_string())?;
    if !(1..=31).contains(&day) {
        return Err("Cutoff day has to be between 1 and 31.".into());
    }
    Ok(day)
}

pub fn parse_date(raw: &str) -> std::result::Result<NaiveDate, String> {
    NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d")
        .map_err(|_| "Enter the date on the previous bill.".to_string())
}

pub fn validate_meter(value: f64) -> std::result::Result<f64, String> {
    if !value.is_finite() || value < 0.0 {
        return Err("Meter reading cannot be negative.".into());
    }
    if value > 100_000_000.0 {
        return Err("That meter reading is too large.".into());
    }
    Ok(round_kwh(value))
}

pub fn validate_people(people: i64) -> std::result::Result<(), String> {
    if !(0..=100).contains(&people) {
        return Err("Enter how many people were home, from 0 to 100.".into());
    }
    Ok(())
}

pub fn validate_settings(
    input: &SettingsInput,
    today: NaiveDate,
) -> std::result::Result<(), String> {
    if !(1..=31).contains(&input.cutoff_day) {
        return Err("Cutoff day has to be between 1 and 31.".into());
    }
    validate_meter(input.baseline_kwh)?;
    let date = parse_date(&input.baseline_on)?;
    if date > today {
        return Err("The previous billing date cannot be in the future.".into());
    }
    Ok(())
}

pub fn ensure_meter_order(baseline_kwh: f64, readings: &[f64]) -> std::result::Result<(), String> {
    let mut previous = baseline_kwh;
    for reading in readings {
        if *reading + 0.000_1 < previous {
            return Err(format!(
                "Meter reading {} is lower than the earlier reading ({}). The meter only moves forward, so correct the earlier number if this one is right.",
                format_kwh(*reading),
                format_kwh(previous),
            ));
        }
        previous = *reading;
    }
    Ok(())
}

pub fn rows(settings: &Settings, readings: &[Reading]) -> Vec<ReadingRow> {
    let mut previous = settings.baseline_kwh;
    let mut previous_at = None;
    let mut out = Vec::with_capacity(readings.len());
    for reading in readings {
        out.push(ReadingRow {
            previous_kwh: previous,
            consumed_kwh: reading.meter_kwh - previous,
            previous_at,
            reading: reading.clone(),
        });
        previous = reading.meter_kwh;
        previous_at = Some(reading.recorded_at);
    }
    out
}

pub fn group_latest_first(settings: &Settings, readings: &[Reading]) -> Vec<DayGroup> {
    let mut chronological = rows(settings, readings);
    chronological.reverse();
    let mut groups: Vec<DayGroup> = Vec::new();
    for row in chronological {
        let day = local_date(row.reading.recorded_at);
        if groups.last().map(|group| group.day) != Some(day) {
            groups.push(DayGroup {
                day,
                rows: Vec::new(),
            });
        }
        groups
            .last_mut()
            .expect("group was just pushed")
            .rows
            .push(row);
    }
    groups
}

pub fn validate_reading_day(
    raw: &str,
    today: NaiveDate,
    baseline_on: &str,
) -> std::result::Result<NaiveDate, String> {
    let day = parse_date(raw)?;
    if day > today {
        return Err("The reading day cannot be in the future.".into());
    }
    if let Ok(baseline) = parse_date(baseline_on) {
        if day < baseline {
            return Err(format!(
                "That day is before the previous billing reading on {}.",
                format_day(baseline)
            ));
        }
    }
    Ok(day)
}

/// Local noon, so a backdated reading stays on the day it belongs to.
pub fn reading_instant(day: NaiveDate) -> std::result::Result<i64, String> {
    day.and_hms_opt(12, 0, 0)
        .ok_or_else(|| "That day could not be saved.".to_string())?
        .and_local_timezone(Local)
        .single()
        .map(|moment| moment.timestamp_millis())
        .ok_or_else(|| "That day could not be saved.".to_string())
}

pub fn meters_in_day_order(items: &mut [OrderedReading]) -> Vec<f64> {
    items.sort_by(|left, right| {
        left.recorded_at
            .cmp(&right.recorded_at)
            .then(left.saved_at.cmp(&right.saved_at))
            .then(left.id.cmp(&right.id))
    });
    items.iter().map(|item| item.meter_kwh).collect()
}

#[derive(Clone, Debug)]
pub struct OrderedReading {
    pub id: i64,
    pub recorded_at: i64,
    pub saved_at: i64,
    pub meter_kwh: f64,
}

/// The meter just before a reading on `day`. A new entry is the latest one that day.
pub fn previous_meter_on_day(
    settings: &Settings,
    readings: &[Reading],
    day: NaiveDate,
    editing: Option<&Reading>,
) -> f64 {
    let mut anchor = settings.baseline_kwh;
    for reading in readings {
        if comes_before(reading, day, editing) {
            anchor = reading.meter_kwh;
        }
    }
    anchor
}

/// The calendar day of the meter this reading is measured against.
pub fn anchor_day(
    settings: &Settings,
    readings: &[Reading],
    day: NaiveDate,
    editing: Option<&Reading>,
) -> Option<NaiveDate> {
    let mut anchor = parse_date(&settings.baseline_on).ok();
    for reading in readings {
        if comes_before(reading, day, editing) {
            anchor = Some(local_date(reading.recorded_at));
        }
    }
    anchor
}

pub fn next_meter_on_day(
    readings: &[Reading],
    day: NaiveDate,
    editing: Option<&Reading>,
) -> Option<f64> {
    readings.iter().find_map(|reading| {
        if editing.is_some_and(|item| item.id == reading.id) || comes_before(reading, day, editing)
        {
            None
        } else {
            Some(reading.meter_kwh)
        }
    })
}

fn comes_before(reading: &Reading, day: NaiveDate, editing: Option<&Reading>) -> bool {
    if editing.is_some_and(|item| item.id == reading.id) {
        return false;
    }
    let reading_day = local_date(reading.recorded_at);
    if reading_day < day {
        return true;
    }
    if reading_day > day {
        return false;
    }
    match editing {
        Some(item) => {
            reading.saved_at < item.saved_at
                || (reading.saved_at == item.saved_at && reading.id < item.id)
        }
        None => true,
    }
}

pub fn entered_label(reading_day: NaiveDate, saved_at: i64) -> String {
    if local_date(saved_at) == reading_day {
        format!("Entered {}", format_clock(saved_at))
    } else {
        format!("Entered {}", format_saved(saved_at))
    }
}

pub fn previous_meter(settings: &Settings, readings: &[Reading], editing: Option<i64>) -> f64 {
    if let Some(id) = editing {
        if let Some(index) = readings.iter().position(|reading| reading.id == id) {
            if index == 0 {
                return settings.baseline_kwh;
            }
            return readings[index - 1].meter_kwh;
        }
    }
    readings
        .last()
        .map(|reading| reading.meter_kwh)
        .unwrap_or(settings.baseline_kwh)
}

pub fn next_meter(readings: &[Reading], editing: i64) -> Option<f64> {
    let index = readings.iter().position(|reading| reading.id == editing)?;
    readings.get(index + 1).map(|reading| reading.meter_kwh)
}

pub fn period_containing(cutoff_day: u8, today: NaiveDate) -> (NaiveDate, NaiveDate, NaiveDate) {
    let cutoff_this_month = date_on(today.year(), today.month(), cutoff_day);
    let start = if today >= cutoff_this_month {
        cutoff_this_month
    } else {
        let (year, month) = shift_month(today.year(), today.month(), -1);
        date_on(year, month, cutoff_day)
    };
    let (next_year, next_month) = shift_month(start.year(), start.month(), 1);
    let next_cutoff = date_on(next_year, next_month, cutoff_day);
    let end = next_cutoff
        .pred_opt()
        .expect("a cutoff date always has a previous day");
    (start, end, next_cutoff)
}

pub fn summarize(settings: &Settings, readings: &[Reading], today: NaiveDate) -> PeriodSummary {
    let (start, end, next_cutoff) = period_containing(settings.cutoff_day, today);
    let (anchor_kwh, latest_kwh, total_kwh, in_period) =
        window_from_rows(&rows(settings, readings), settings.baseline_kwh, start, end);
    PeriodSummary {
        start,
        end,
        next_cutoff,
        anchor_kwh,
        latest_kwh,
        total_kwh,
        readings_in_period: in_period.len(),
    }
}

/// One cutoff window. The current window is always included, even at 0 kWh.
/// Older windows appear only when a reading was saved in them.
#[derive(Clone, Debug, PartialEq)]
pub struct PeriodReport {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub next_cutoff: NaiveDate,
    pub anchor_kwh: f64,
    pub latest_kwh: Option<f64>,
    pub total_kwh: f64,
    pub current: bool,
    pub rows: Vec<ReadingRow>,
}

pub fn reports(settings: &Settings, readings: &[Reading], today: NaiveDate) -> Vec<PeriodReport> {
    let all = rows(settings, readings);
    let current = period_containing(settings.cutoff_day, today);
    let mut windows = Vec::new();
    for row in &all {
        let day = local_date(row.reading.recorded_at);
        let window = period_containing(settings.cutoff_day, day);
        if windows.last() != Some(&window) {
            windows.push(window);
        }
    }
    if !windows.contains(&current) {
        windows.push(current);
    }
    windows.sort_by(|left, right| right.0.cmp(&left.0));
    windows
        .into_iter()
        .map(|(start, end, next_cutoff)| {
            let (anchor_kwh, latest_kwh, total_kwh, rows) =
                window_from_rows(&all, settings.baseline_kwh, start, end);
            PeriodReport {
                start,
                end,
                next_cutoff,
                anchor_kwh,
                latest_kwh,
                total_kwh,
                current: start == current.0,
                rows,
            }
        })
        .collect()
}

fn window_from_rows(
    all: &[ReadingRow],
    baseline_kwh: f64,
    start: NaiveDate,
    end: NaiveDate,
) -> (f64, Option<f64>, f64, Vec<ReadingRow>) {
    let mut anchor = baseline_kwh;
    let mut in_period = Vec::new();
    for row in all {
        let day = local_date(row.reading.recorded_at);
        if day < start {
            anchor = row.reading.meter_kwh;
        } else if day <= end {
            in_period.push(row.clone());
        }
    }
    let latest = in_period.last().map(|row| row.reading.meter_kwh);
    let total = latest.map(|value| value - anchor).unwrap_or(0.0);
    (anchor, latest, total, in_period)
}

pub fn format_kwh(value: f64) -> String {
    let negative = value < 0.0;
    let text = format!("{:.2}", value.abs());
    let (whole, frac) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let mut grouped = String::new();
    for (index, ch) in whole.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    let whole: String = grouped.chars().rev().collect();
    let frac = frac.trim_end_matches('0');
    let body = if frac.is_empty() {
        whole
    } else {
        format!("{whole}.{frac}")
    };
    if negative {
        format!("-{body}")
    } else {
        body
    }
}

pub fn format_input_kwh(value: f64) -> String {
    format!("{:.2}", round_kwh(value))
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

pub fn format_day(date: NaiveDate) -> String {
    date.format("%b %-d, %Y").to_string()
}

pub fn format_span(start: NaiveDate, end: NaiveDate) -> String {
    if start.year() == end.year() {
        format!("{} – {}", start.format("%b %-d"), format_day(end))
    } else {
        format!("{} – {}", format_day(start), format_day(end))
    }
}

pub fn format_saved(ms: i64) -> String {
    let utc =
        DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_else(|| DateTime::<Utc>::UNIX_EPOCH);
    utc.with_timezone(&Local)
        .format("%b %-d, %Y · %-I:%M %p")
        .to_string()
}

pub fn format_clock(ms: i64) -> String {
    let utc =
        DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_else(|| DateTime::<Utc>::UNIX_EPOCH);
    utc.with_timezone(&Local).format("%-I:%M %p").to_string()
}

/// Days from the previous meter to this one. Nov 21 to Nov 23 is 2.
pub fn day_span(start: NaiveDate, end: NaiveDate) -> Option<i64> {
    let days = (end - start).num_days();
    (days > 0).then_some(days)
}

pub fn reading_span_days(
    previous_at: Option<i64>,
    recorded_at: i64,
    baseline_on: &str,
) -> Option<i64> {
    let start = match previous_at {
        Some(ms) => local_date(ms),
        None => parse_date(baseline_on).ok()?,
    };
    day_span(start, local_date(recorded_at))
}

/// kWh used, split evenly across each day since the previous meter.
pub fn average_per_day(consumed_kwh: f64, days: i64) -> Option<f64> {
    (days > 0).then_some(consumed_kwh / days as f64)
}

pub fn gap_label(previous_at: Option<i64>, recorded_at: i64, baseline_on: &str) -> String {
    let Some(previous_at) = previous_at else {
        let when = parse_date(baseline_on)
            .map(|date| format_day(date))
            .unwrap_or_else(|_| baseline_on.to_string());
        return format!("since the previous billing reading on {when}");
    };
    let days = (local_date(recorded_at) - local_date(previous_at)).num_days();
    if days <= 0 {
        return "same day as the previous reading".into();
    }
    if days == 1 {
        "1 day since the previous reading".into()
    } else {
        format!("{days} days since the previous reading")
    }
}

pub fn local_date(ms: i64) -> NaiveDate {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .unwrap_or_else(|| DateTime::<Utc>::UNIX_EPOCH)
        .with_timezone(&Local)
        .date_naive()
}

fn round_kwh(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn date_on(year: i32, month: u32, day: u8) -> NaiveDate {
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("month is 1..=12");
    let last = next_month
        .pred_opt()
        .expect("the first of a month has a previous day")
        .day();
    let day = u32::from(day).clamp(1, last);
    NaiveDate::from_ymd_opt(year, month, day).expect("clamped day is valid")
}

fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let index = year * 12 + (month as i32 - 1) + delta;
    let shifted_year = index.div_euclid(12);
    let shifted_month = index.rem_euclid(12) + 1;
    (shifted_year, shifted_month as u32)
}

#[cfg(test)]
mod tests {
    use chrono::{Local, NaiveDate};

    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn reading(id: i64, meter: f64, people: i64, at: i64) -> Reading {
        Reading {
            id,
            meter_kwh: meter,
            people,
            recorded_at: at,
            saved_at: at,
            updated_at: None,
        }
    }

    #[test]
    fn parses_meter_numbers_with_commas() {
        assert_eq!(parse_meter("10,000").unwrap(), 10000.0);
        assert_eq!(parse_meter(" 10000.5 ").unwrap(), 10000.5);
        assert!(parse_meter("-1").is_err());
        assert!(parse_meter("meter").is_err());
    }

    #[test]
    fn rejects_a_reading_that_moves_backward() {
        let error = ensure_meter_order(10000.0, &[10030.0, 10010.0]).unwrap_err();
        assert!(error.contains("10,010"));
        assert!(ensure_meter_order(10000.0, &[10000.0, 10025.5]).is_ok());
    }

    #[test]
    fn consumption_is_the_gap_from_the_previous_meter() {
        let settings = Settings {
            cutoff_day: 15,
            baseline_kwh: 10000.0,
            baseline_on: "2026-10-15".into(),
            updated_at: 0,
        };
        let readings = vec![reading(1, 10030.0, 4, 1), reading(2, 10045.5, 3, 2)];
        let rows = rows(&settings, &readings);
        assert_eq!(rows[0].consumed_kwh, 30.0);
        assert_eq!(rows[0].previous_at, None);
        assert_eq!(rows[1].consumed_kwh, 15.5);
        assert_eq!(rows[1].previous_at, Some(1));
        assert_eq!(previous_meter(&settings, &readings, None), 10045.5);
        assert_eq!(previous_meter(&settings, &readings, Some(2)), 10030.0);
        assert_eq!(next_meter(&readings, 1), Some(10045.5));
    }

    #[test]
    fn a_previous_day_slots_in_before_a_later_reading() {
        let settings = Settings {
            cutoff_day: 15,
            baseline_kwh: 10000.0,
            baseline_on: "2026-10-15".into(),
            updated_at: 0,
        };
        let today = date(2026, 11, 27);
        let yesterday = date(2026, 11, 26);
        let readings = vec![reading(1, 10040.0, 4, reading_instant(today).unwrap())];
        assert_eq!(
            previous_meter_on_day(&settings, &readings, yesterday, None),
            10000.0
        );
        assert_eq!(next_meter_on_day(&readings, yesterday, None), Some(10040.0));
        let yesterday_reading = reading(2, 10020.0, 2, reading_instant(yesterday).unwrap());
        let both = vec![
            yesterday_reading.clone(),
            reading(1, 10040.0, 4, reading_instant(today).unwrap()),
        ];
        assert_eq!(
            next_meter_on_day(&both, yesterday, Some(&yesterday_reading)),
            Some(10040.0)
        );

        let mut slots = vec![
            OrderedReading {
                id: 1,
                recorded_at: reading_instant(today).unwrap(),
                saved_at: 20,
                meter_kwh: 10040.0,
            },
            OrderedReading {
                id: 2,
                recorded_at: reading_instant(yesterday).unwrap(),
                saved_at: 30,
                meter_kwh: 10020.0,
            },
        ];
        assert_eq!(meters_in_day_order(&mut slots), vec![10020.0, 10040.0]);
        assert!(ensure_meter_order(10000.0, &meters_in_day_order(&mut slots)).is_ok());

        slots[0].meter_kwh = 10050.0;
        let ordered = meters_in_day_order(&mut slots);
        assert!(ensure_meter_order(10000.0, &ordered).is_err());
        assert!(validate_reading_day("2026-11-28", today, "2026-10-15").is_err());
        assert!(validate_reading_day("2026-10-01", today, "2026-10-15").is_err());
        assert_eq!(
            validate_reading_day("2026-11-26", today, "2026-10-15").unwrap(),
            yesterday
        );
    }

    #[test]
    fn a_missed_day_is_averaged_across_the_gap() {
        let settings = Settings {
            cutoff_day: 21,
            baseline_kwh: 12763.0,
            baseline_on: "2026-11-20".into(),
            updated_at: 0,
        };
        let readings = vec![
            reading(1, 12777.0, 1, reading_instant(date(2026, 11, 21)).unwrap()),
            reading(2, 12799.0, 1, reading_instant(date(2026, 11, 23)).unwrap()),
        ];
        let rows = rows(&settings, &readings);
        assert_eq!(rows[1].consumed_kwh, 22.0);
        let days = reading_span_days(
            rows[1].previous_at,
            rows[1].reading.recorded_at,
            &settings.baseline_on,
        )
        .unwrap();
        assert_eq!(days, 2);
        assert_eq!(average_per_day(rows[1].consumed_kwh, days), Some(11.0));
        assert_eq!(
            reading_span_days(None, rows[0].reading.recorded_at, &settings.baseline_on),
            Some(1)
        );
    }

    #[test]
    fn bill_window_follows_the_cutoff_day() {
        let (start, end, next) = period_containing(15, date(2026, 11, 27));
        assert_eq!(start, date(2026, 11, 15));
        assert_eq!(end, date(2026, 12, 14));
        assert_eq!(next, date(2026, 12, 15));

        let (start, end, next) = period_containing(15, date(2026, 11, 10));
        assert_eq!(start, date(2026, 10, 15));
        assert_eq!(end, date(2026, 11, 14));
        assert_eq!(next, date(2026, 11, 15));
    }

    #[test]
    fn short_months_clamp_a_31st_cutoff() {
        let (start, end, next) = period_containing(31, date(2025, 3, 1));
        assert_eq!(start, date(2025, 2, 28));
        assert_eq!(end, date(2025, 3, 30));
        assert_eq!(next, date(2025, 3, 31));
    }

    #[test]
    fn a_new_cutoff_starts_at_zero_and_keeps_the_saved_month() {
        let settings = Settings {
            cutoff_day: 21,
            baseline_kwh: 12763.0,
            baseline_on: "2026-11-20".into(),
            updated_at: 0,
        };
        let readings = vec![
            reading(1, 12777.0, 1, local_noon(2026, 11, 21)),
            reading(2, 12799.0, 1, local_noon(2026, 11, 23)),
            reading(3, 12859.0, 1, local_noon(2026, 11, 27)),
        ];

        let during = reports(&settings, &readings, date(2026, 11, 27));
        assert_eq!(during.len(), 1);
        assert!(during[0].current);
        assert_eq!(during[0].total_kwh, 96.0);
        assert_eq!(during[0].rows.len(), 3);

        let after = reports(&settings, &readings, date(2026, 12, 21));
        assert_eq!(after.len(), 2);
        assert_eq!(after[0].start, date(2026, 12, 21));
        assert!(after[0].current);
        assert_eq!(after[0].total_kwh, 0.0);
        assert!(after[0].rows.is_empty());
        assert_eq!(after[0].anchor_kwh, 12859.0);
        assert_eq!(after[1].start, date(2026, 11, 21));
        assert!(!after[1].current);
        assert_eq!(after[1].total_kwh, 96.0);
        assert_eq!(after[1].latest_kwh, Some(12859.0));
        assert_eq!(after[1].rows.len(), 3);
    }

    #[test]
    fn period_total_uses_the_last_meter_before_cutoff() {
        let settings = Settings {
            cutoff_day: 15,
            baseline_kwh: 10000.0,
            baseline_on: "2026-10-01".into(),
            updated_at: 0,
        };
        // Noon local time stays on that calendar day in the machine's timezone.
        let readings = vec![
            reading(1, 10040.0, 4, local_noon(2026, 11, 10)),
            reading(2, 10100.0, 4, local_noon(2026, 11, 20)),
        ];
        let summary = summarize(&settings, &readings, date(2026, 11, 27));
        assert_eq!(summary.anchor_kwh, 10040.0);
        assert_eq!(summary.latest_kwh, Some(10100.0));
        assert_eq!(summary.total_kwh, 60.0);
        assert_eq!(summary.readings_in_period, 1);
    }

    fn local_noon(year: i32, month: u32, day: u32) -> i64 {
        NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap()
            .and_local_timezone(Local)
            .single()
            .unwrap()
            .timestamp_millis()
    }
}

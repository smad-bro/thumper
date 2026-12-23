//! On-demand comparisons. Each observed local day has one vote. Keep the
//! comparison day out of the median and never treat missing days as zero.
use crate::health::{Signal, Window};
use chrono::{DateTime, Days, NaiveDate, TimeDelta};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const DAYS: u64 = 28;
pub const MIN_DAYS: usize = 7;
pub const SIGNALS: [Signal; 4] = [Signal::Sleep, Signal::Steps, Signal::Rest, Signal::Hrv];

pub fn period(today: NaiveDate, end: NaiveDate) -> Option<Window> {
    let target = today.pred_opt()?.min(end);
    Some(Window {
        start: target.checked_sub_days(Days::new(DAYS))?,
        end: target,
    })
}

pub fn local_day(row: &Value, offset: i32) -> Option<NaiveDate> {
    if let Some(day) = row["date"].as_str() {
        return day.parse().ok();
    }
    // Google Health assigns sleep to its civil wake date, including after travel.
    let end = DateTime::parse_from_rfc3339(row["end"].as_str()?).ok()?;
    let secs = row["end_utc_offset"]
        .as_str()
        .and_then(|v| v.strip_suffix('s')?.parse::<i64>().ok())
        .filter(|s| (-86400..=86400).contains(s))
        .unwrap_or(i64::from(offset) * 60);
    end.naive_utc()
        .checked_add_signed(TimeDelta::seconds(secs))
        .map(|dt| dt.date())
}

fn round(value: f64) -> f64 {
    (value * 100.).round() / 100.
}

pub fn summarize(
    signal: Signal,
    rows: &[Value],
    range: Window,
    offset: i32,
    changes: bool,
) -> Option<Value> {
    let (field, unit) = match signal {
        Signal::Steps => ("steps", "steps"),
        Signal::Sleep => ("minutes_asleep", "minutes"),
        Signal::Rest => ("bpm", "bpm"),
        Signal::Hrv => ("rmssd_ms", "ms"),
        _ => return None,
    };
    let mut days = BTreeMap::new();
    for row in rows {
        if signal == Signal::Sleep && row["main"] != true {
            continue;
        }
        let Some(date) = local_day(row, offset) else {
            continue;
        };
        if date < range.start || date > range.end {
            continue;
        }
        let Some(value) = row[field].as_f64().filter(|v| v.is_finite() && *v >= 0.) else {
            continue;
        };
        // Omit conflicting records rather than arbitrarily selecting one.
        days.entry(date)
            .and_modify(|old| {
                if *old != Some(value) {
                    *old = None
                }
            })
            .or_insert(Some(value));
    }
    let last = days.remove(&range.end).flatten();
    let mut samples = days.into_values().flatten().collect::<Vec<_>>();
    samples.sort_by(f64::total_cmp);
    let n = samples.len();
    let mid = n / 2;
    let median = (n >= MIN_DAYS).then(|| {
        if n % 2 == 1 {
            samples[mid]
        } else {
            (samples[mid - 1] + samples[mid]) / 2.
        }
    });
    let mut result = json!({"unit":unit,"field":field,"observed_days":n,"median":median.map(round),
        "status":if median.is_some(){"available"}else{"insufficient_data"}});
    if changes {
        result["value"] = json!(last);
        result["change_from_median"] = json!(last.zip(median).map(|(v, m)| round(v - m)));
    }
    Some(result)
}

pub fn report(period: Window, metrics: Value, changes: bool) -> Value {
    let mut v = json!({"from":period.start.to_string(),"until":period.end.pred_opt().map(|d|d.to_string()),
        "method":"median of distinct observed days, main sleep only","minimum_days":MIN_DAYS,"metrics":metrics});
    if changes {
        v["comparison_date"] = json!(period.end.to_string());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn range() -> Window {
        let today = "2024-03-01".parse().unwrap();
        period(today, today).unwrap()
    }

    #[test]
    fn excludes_comparison_day_and_incomplete_today() {
        let w = range();
        assert_eq!(w.start.to_string(), "2024-02-01");
        assert_eq!(w.end.to_string(), "2024-02-29");
        let mut rows = (1..=28)
            .map(|i| json!({"date":format!("2024-02-{i:02}"),"steps":i}))
            .collect::<Vec<_>>();
        rows.extend([
            json!({"date":"2024-02-29","steps":36}),
            json!({"date":"2024-03-01","steps":12}),
            json!({"date":"2024-01-31","steps":86}),
        ]);
        let v = summarize(Signal::Steps, &rows, w, 0, true).unwrap();
        assert_eq!(v["observed_days"], 28);
        assert_eq!(v["median"], 14.5);
        assert_eq!(v["change_from_median"], 21.5);
        let b = summarize(Signal::Steps, &rows, w, 0, false).unwrap();
        assert!(b.get("value").is_none() && b.get("change_from_median").is_none());
        let past = period(w.end, w.start).unwrap();
        assert_eq!(past.end, w.start);
    }

    #[test]
    fn sparse_or_ambiguous_days_are_unknown_but_zero_is_valid() {
        let mut rows = (1..=7)
            .map(|i| json!({"date":format!("2024-02-{i:02}"),"steps":i-1}))
            .collect::<Vec<_>>();
        rows.extend([
            json!({"date":"2024-02-02","steps":1}),
            json!({"date":"2024-02-08","steps":null}),
        ]);
        let v = summarize(Signal::Steps, &rows, range(), 0, true).unwrap();
        assert_eq!(v["observed_days"], 7);
        assert_eq!(v["median"], 3.0);
        assert!(v["value"].is_null() && v["change_from_median"].is_null());
        rows.push(json!({"date":"2024-02-02","steps":100}));
        let v = summarize(Signal::Steps, &rows, range(), 0, true).unwrap();
        assert_eq!(v["observed_days"], 6);
        assert_eq!(v["status"], "insufficient_data");
        assert!(v["median"].is_null());
    }

    #[test]
    fn use_local_wake_day_and_only_main_sleep() {
        let rows = [
            json!({"main":true,"end":"2024-02-28T23:30:00Z","end_utc_offset":"14400s","minutes_asleep":410}),
            json!({"main":false,"end":"2024-02-29T12:00:00Z","minutes_asleep":22}),
            json!({"main":true,"end":"2024-02-01T02:00:00Z","minutes_asleep":400}),
        ];
        let v = summarize(Signal::Sleep, &rows, range(), -240, true).unwrap();
        assert_eq!(v["observed_days"], 0);
        assert_eq!(v["value"], 410.0);
        assert_eq!(v["unit"], "minutes");
        assert_eq!(local_day(&rows[2], -240).unwrap().to_string(), "2024-01-31");
    }
}

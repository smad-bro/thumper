//! Owner-only aggregate reports. Counters contain no messages, request arguments,
//! IP addresses, raw keys, names or health values.
use crate::{baseline, health::Signal, vault::Vault};
use chrono::{Days, NaiveDate};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
pub const KEEP: i64 = 30;
pub const SECONDS: i64 = 86400;
pub const KINDS: [(&str, &str); 5] = [
    ("health", "Daily readings"),
    ("baseline", "Baseline"),
    ("insights", "Changes"),
    ("discovery", "Connection checks"),
    ("other", "Other requests"),
];
pub fn day(at: i64, offset: i32) -> i64 {
    (at + i64::from(offset) * 60).div_euclid(SECONDS)
}
pub fn date(day: i64) -> NaiveDate {
    NaiveDate::default()
        .checked_add_signed(chrono::TimeDelta::days(day))
        .unwrap_or_default()
}

#[derive(Default)]
pub struct Event {
    pub listed: bool,
    pub kind: &'static str,
    pub failed: bool,
    pub partial: bool,
    pub observed: bool,
}
impl Event {
    pub fn new(path: &str) -> Self {
        let kind = match path.strip_prefix("/v1/") {
            Some("baseline") => "baseline",
            Some("insights") => "insights",
            Some(metric) if crate::health::signals(metric).is_some() => "health",
            _ => "other",
        };
        Self {
            kind,
            ..Self::default()
        }
    }
    pub fn mcp(&mut self, input: &Value) {
        self.kind = match input["method"].as_str() {
            Some("initialize" | "tools/list" | "ping" | "notifications/initialized") => "discovery",
            Some("tools/call") => match input["params"]["name"].as_str() {
                Some("get_health") => "health",
                Some("get_baseline") => "baseline",
                Some("get_insights") => "insights",
                _ => "other",
            },
            _ => "other",
        };
    }
    pub fn inspect(&mut self, data: &Value) {
        self.partial = data["errors"].as_object().is_some_and(|o| !o.is_empty());
        self.observed = data["data"].as_object().is_some_and(|o| {
            o.values()
                .any(|s| s.as_array().is_some_and(|a| !a.is_empty()))
        }) || ["baseline", "insights"].iter().any(|k| {
            data[k]["metrics"].as_object().is_some_and(|m| {
                m.values().any(|r| {
                    r["observed_days"].as_u64().unwrap_or_default() > 0 || r["value"].is_number()
                })
            })
        });
    }
}

#[derive(Deserialize, Default, Clone)]
pub struct Row {
    pub day: i64,
    pub key_id: String,
    pub kind: String,
    pub calls: i64,
    pub failed: i64,
    pub partial: i64,
    pub mcp: i64,
    pub elapsed: i64,
    pub last_at: i64,
    pub last_data: i64,
}
#[derive(Default, Clone)]
pub struct Totals {
    pub calls: i64,
    pub failed: i64,
    pub partial: i64,
    pub mcp: i64,
    pub elapsed: i64,
    pub last_at: i64,
    pub last_data: i64,
}
impl Totals {
    fn add(&mut self, row: &Row) {
        self.calls += row.calls;
        self.failed += row.failed;
        self.partial += row.partial;
        self.mcp += row.mcp;
        self.elapsed += row.elapsed;
        self.last_at = self.last_at.max(row.last_at);
        self.last_data = self.last_data.max(row.last_data);
    }
}

/// Overview summaries come from the same aggregate rows as Reports. A request
/// timestamp alone is not evidence that any health data left the Worker.
#[derive(Default)]
pub struct Activity {
    pub last_health: i64,
    pub health_kind: &'static str,
    pub checks: i64,
}
impl Activity {
    fn observe(&mut self, row: &Row) {
        match row.kind.as_str() {
            "discovery" => self.checks += row.calls,
            "health" | "baseline" | "insights" if row.last_data > self.last_health => {
                self.last_health = row.last_data;
                self.health_kind = match row.kind.as_str() {
                    "baseline" => "Baseline",
                    "insights" => "Changes",
                    _ => "Readings",
                };
            }
            _ => {}
        }
    }
}
#[derive(Default)]
pub struct Report {
    pub activity: BTreeMap<String, Activity>,
    pub selected: String,
    pub days: i64,
    pub daily: BTreeMap<i64, Totals>,
    pub agents: BTreeMap<String, Totals>,
    pub tools: BTreeMap<String, Totals>,
    pub total: Totals,
    pub last_read: i64,
    pub refreshed: i64,
    pub freshness: Option<Check>,
}

impl Report {
    pub fn build(v: &Vault, at: i64, days: i64, selected: &str, rows: &[Row]) -> Self {
        let end = day(at, v.offset);
        let start = end - days + 1;
        let mut r = Self {
            days,
            refreshed: at,
            selected: selected.to_string(),
            ..Default::default()
        };
        for d in start..=end {
            r.daily.insert(d, Totals::default());
        }
        for row in rows {
            // Keep historical request totals without exposing retired tool labels.
            let family = if row.kind == "profile" {
                "other"
            } else {
                row.kind.as_str()
            };
            if row.day <= end
                && row.day >= start
                && (selected.is_empty() || selected == row.key_id)
                && v.agents.iter().any(|a| a.id() == row.key_id)
                && KINDS.iter().any(|(k, _)| *k == family)
            {
                r.activity
                    .entry(row.key_id.clone())
                    .or_default()
                    .observe(row);
                r.daily.entry(row.day).or_default().add(row);
                r.agents.entry(row.key_id.clone()).or_default().add(row);
                r.tools.entry(family.to_string()).or_default().add(row);
                r.total.add(row);
                if matches!(row.kind.as_str(), "health" | "baseline" | "insights") {
                    r.last_read = r.last_read.max(row.last_data);
                }
            }
        }
        r
    }
    pub fn csv(&self) -> String {
        use std::fmt::Write;
        let mut csv = String::from("date,requests,completed,partial,failed,mcp,rest,mean_ms\r\n");
        for (d, t) in &self.daily {
            let avg = t
                .elapsed
                .checked_div(t.calls)
                .map(|s| s.to_string())
                .unwrap_or_default();
            let _ = write!(
                csv,
                "{},{},{},{},{},{},{},{}\r\n",
                date(*d),
                t.calls,
                t.calls - t.failed - t.partial,
                t.partial,
                t.failed,
                t.mcp,
                t.calls - t.mcp,
                avg
            );
        }
        csv
    }
}
pub const SIGNALS: [(Signal, &str); 9] = [
    (Signal::Steps, "Steps"),
    (Signal::Distance, "Distance"),
    (Signal::Exercise, "Workouts"),
    (Signal::Sleep, "Sleep session"),
    (Signal::Heart, "Heart rate"),
    (Signal::Rest, "Resting heart rate"),
    (Signal::Hrv, "HRV"),
    (Signal::Oxygen, "Oxygen saturation"),
    (Signal::Respiration, "Respiration"),
];
pub struct Check {
    pub refreshed: i64,
    pub readings: Vec<(&'static str, Result<Option<Latest>, &'static str>)>,
}
pub struct Latest {
    pub day: NaiveDate,
    pub value: String,
}
pub fn latest(signal: Signal, rows: &[Value], today: NaiveDate, offset: i32) -> Option<Latest> {
    use Signal::*;
    let start = today.checked_sub_days(Days::new(6))?;
    let (key, unit) = match signal {
        Steps => ("steps", "steps"),
        Distance => ("millimeters", "km"),
        Sleep => ("minutes_asleep", "min"),
        Heart => ("mean_bpm", "bpm avg"),
        Rest => ("bpm", "bpm"),
        Hrv => ("rmssd_ms", "ms"),
        Oxygen => ("mean_percent", "%"),
        Respiration => ("breaths_per_minute", "breaths/min"),
        Exercise => ("type", ""),
    };
    rows.iter()
        .filter_map(|row| {
            let day = if signal == Exercise {
                let at = chrono::DateTime::parse_from_rfc3339(row["start"].as_str()?).ok()?;
                (at.naive_utc() + chrono::TimeDelta::minutes(i64::from(offset))).date()
            } else {
                baseline::local_day(row, offset)?
            };
            if day < start || day > today {
                return None;
            }
            let value = if signal == Exercise {
                row[key].as_str()?.replace('_', " ").to_lowercase()
            } else {
                let n = row[key].as_f64()?;
                match signal {
                    Distance => format!("{:.2} km", n / 1_000_000.),
                    Sleep => format!("{} h {} min", n as u64 / 60, n as u64 % 60),
                    Steps => format!("{n:.0} steps"),
                    _ => format!("{} {unit}", (n * 10.).round() / 10.),
                }
            };
            let time = row["end"]
                .as_str()
                .or_else(|| row["start"].as_str())
                .unwrap_or_default();
            Some((day, time, value))
        })
        .max_by_key(|(day, time, _)| (*day, *time))
        .map(|(day, _, value)| Latest { day, value })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sharing::Access;
    use serde_json::json;

    #[test]
    fn local_boundaries_and_real_dates() {
        assert_eq!(date(0).to_string(), "1970-01-01");
        assert_eq!(day(19 * 3600, 240), 0);
        assert_eq!(day(20 * 3600, 240), 1);
        assert_eq!(day(0, -60), -1);
        assert_eq!(date(day(1709251199, 0)).to_string(), "2024-02-29");
    }

    #[test]
    fn summarize_active_keys_in_range_and_export_aggregate_only() {
        let mut v = Vault {
            refresh: "fake".into(),
            ..Default::default()
        };
        v.issue("=example", "MCP", 0, Access::readings()).unwrap();
        v.issue("second", "Muse", 0, Access::readings()).unwrap();
        let k = v.agents[0].id();
        let other = v.agents[1].id();
        let row = |n: i64, id: &str, tool: &str| Row {
            day: n,
            key_id: id.into(),
            kind: tool.into(),
            calls: 4,
            mcp: 2,
            failed: 1,
            partial: 1,
            elapsed: 200,
            last_at: n * SECONDS,
            last_data: n * SECONDS - 1,
        };
        let rows = [
            row(7, k, "health"),
            row(8, other, "discovery"),
            row(13, k, "profile"),
            row(14, k, "health"),
            row(8, "removed", "health"),
            row(6, k, "baseline"),
            row(8, k, "unknown"),
        ];
        let report = Report::build(&v, 13 * SECONDS, 7, "", &rows);
        assert_eq!(report.daily.len(), 7);
        assert_eq!(report.total.calls, 12);
        assert_eq!(report.total.failed, 3);
        assert_eq!(report.total.partial, 3);
        assert_eq!(report.agents.len(), 2);
        assert_eq!(report.tools.len(), 3);
        assert_eq!(report.last_read, 7 * SECONDS - 1);
        let scoped = Report::build(&v, 13 * SECONDS, 7, k, &rows);
        assert_eq!(scoped.total.calls, 8);
        let csv = scoped.csv();
        assert_eq!(csv.lines().count(), 8);
        assert!(csv.contains("1970-01-08,4,2,1,1,2,2,50\r\n"));
        assert!(!csv.contains(k) && !csv.contains("example"));
        assert_eq!(
            Report::build(&v, 13 * SECONDS, 30, "", &rows).total.calls,
            16
        );
    }

    #[test]
    fn discovery_is_separate_from_reads() {
        let mut e = Event::new("/mcp");
        e.mcp(&json!({"method":"tools/list"}));
        assert_eq!(e.kind, "discovery");
        assert!(!e.observed);
        e.mcp(&json!({"method":"tools/call","params":{"name":"get_health"}}));
        e.inspect(&json!({"data":{"steps":[]},"errors":{}}));
        assert!(!e.observed);
        assert_eq!(e.kind, "health");
        e.inspect(&json!({"data":{"steps":[{"steps":0}]},"errors":{"sleep":"unavailable"}}));
        assert!(e.partial && e.observed);
        e.mcp(&json!({"method":"tools/call","params":{"name":"sensitive user input"}}));
        assert_eq!(e.kind, "other");
        assert_eq!(Event::new("/v1/insights").kind, "insights");
        assert_eq!(Event::new("/v1/unknown").kind, "other");
        assert_eq!(Event::new("/v1/summary").kind, "health");
    }

    #[test]
    fn freshness_uses_the_latest_available_record_in_local_week() {
        let today = "2026-12-01".parse().unwrap();
        let records = [
            json!({"date":"2026-12-01","steps":null}),
            json!({"date":"2026-11-30","steps":0}),
            json!({"date":"2026-11-29","steps":1204}),
            json!({"date":"2026-12-02","steps":42}),
        ];
        let hit = latest(Signal::Steps, &records, today, 0).unwrap();
        assert_eq!(hit.day.to_string(), "2026-11-30");
        assert_eq!(hit.value, "0 steps");
        assert!(
            latest(
                Signal::Steps,
                &[json!({"date":"2026-11-24","steps":1})],
                today,
                0
            )
            .is_none()
        );
        let sleep = latest(
            Signal::Sleep,
            &[json!({"end":"2026-11-30T23:01:00Z","minutes_asleep":432,"end_utc_offset":"7200s"})],
            today,
            0,
        )
        .unwrap();
        assert_eq!(sleep.day, today);
        assert_eq!(sleep.value, "7 h 12 min");
        let walk = latest(
            Signal::Exercise,
            &[json!({"start":"2026-11-30T23:01:00Z","type":"OUTDOOR_WALK"})],
            today,
            240,
        )
        .unwrap();
        assert_eq!(walk.day, today);
        assert_eq!(walk.value, "outdoor walk");
    }
}

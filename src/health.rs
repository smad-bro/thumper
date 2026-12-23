//! Google Health v4 requests and an explicit allowlist of fields safe to share.
use chrono::{Datelike, Days, NaiveDate};
use serde_json::{Value, json};
use url::Url;

pub const WEARABLES: &str = "users/me/dataSourceFamilies/google-wearables";
pub const METRICS: &[&str] = &[
    "summary",
    "today",
    "activity",
    "steps",
    "sleep",
    "heart-rate",
    "hrv",
    "recovery",
    "workouts",
    "trends",
    "resting-heart-rate",
    "oxygen",
    "respiration",
    "distance",
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    Steps,
    Distance,
    Sleep,
    Heart,
    Rest,
    Hrv,
    Exercise,
    Oxygen,
    Respiration,
}
use Signal::*;
pub fn signals(metric: &str) -> Option<&'static [Signal]> {
    Some(match metric {
        "summary" | "today" | "trends" => &[Steps, Sleep, Rest, Hrv],
        "activity" => &[Steps, Distance, Exercise],
        "recovery" => &[Sleep, Rest, Hrv, Oxygen, Respiration],
        "steps" => &[Steps],
        "distance" => &[Distance],
        "sleep" => &[Sleep],
        "heart-rate" => &[Heart],
        "resting-heart-rate" => &[Rest],
        "hrv" => &[Hrv],
        "workouts" => &[Exercise],
        "oxygen" => &[Oxygen],
        "respiration" => &[Respiration],
        _ => return None,
    })
}
#[derive(Copy, Clone, Debug)]
pub struct Window {
    pub start: NaiveDate,
    pub end: NaiveDate,
}
impl Window {
    pub fn parse(
        today: NaiveDate,
        metric: &str,
        days: Option<u64>,
        until: Option<&str>,
    ) -> Option<Self> {
        let last = match until {
            Some(d) => {
                let parsed = d.parse::<NaiveDate>().ok()?;
                if parsed.to_string() != d {
                    return None;
                }
                parsed
            }
            None => today,
        };
        let n = days.unwrap_or(if metric == "trends" { 7 } else { 1 });
        if !(1..=30).contains(&n)
            || last > today
            || last.year() < 2000
            || (metric == "today" && (n != 1 || last != today))
        {
            return None;
        }
        Some(Self {
            start: last.checked_sub_days(Days::new(n - 1))?,
            end: last.succ_opt()?,
        })
    }
    pub fn chunks(self, s: Signal) -> Vec<Self> {
        let mut start = self.start;
        let mut chunks = Vec::new();
        while start < self.end {
            let end = if s == Heart {
                start
                    .checked_add_days(Days::new(14))
                    .unwrap_or(self.end)
                    .min(self.end)
            } else {
                self.end
            };
            chunks.push(Self { start, end });
            start = end;
        }
        chunks
    }
}
fn civil(date: NaiveDate) -> Value {
    json!({"date":{"year":date.year(),"month":date.month(),"day":date.day()},"time":{"hours":0,"minutes":0,"seconds":0}})
}
fn date(v: &Value) -> Option<String> {
    let d = NaiveDate::from_ymd_opt(
        v["year"].as_i64()?.try_into().ok()?,
        v["month"].as_u64()?.try_into().ok()?,
        v["day"].as_u64()?.try_into().ok()?,
    )?;
    Some(d.to_string())
}
fn number(v: &Value) -> Value {
    if v.is_number() {
        return v.clone();
    }
    let Some(s) = v.as_str() else {
        return Value::Null;
    };
    if let Ok(i) = s.parse::<i64>() {
        json!(i)
    } else {
        json!(s.parse::<f64>().ok().filter(|x| x.is_finite()))
    }
}
impl Signal {
    pub fn name(self) -> &'static str {
        match self {
            Steps => "steps",
            Distance => "distance",
            Sleep => "sleep",
            Heart => "heart-rate",
            Rest => "daily-resting-heart-rate",
            Hrv => "daily-heart-rate-variability",
            Exercise => "exercise",
            Oxygen => "daily-oxygen-saturation",
            Respiration => "daily-respiratory-rate",
        }
    }
    fn field(self) -> &'static str {
        match self {
            Steps => "steps",
            Distance => "distance",
            Sleep => "sleep",
            Heart => "heartRate",
            Rest => "dailyRestingHeartRate",
            Hrv => "dailyHeartRateVariability",
            Exercise => "exercise",
            Oxygen => "dailyOxygenSaturation",
            Respiration => "dailyRespiratoryRate",
        }
    }
    fn rollup(self) -> bool {
        matches!(self, Steps | Heart | Distance)
    }
    pub fn collection(self) -> &'static str {
        if self.rollup() {
            "rollupDataPoints"
        } else {
            "dataPoints"
        }
    }
    pub fn request(
        self,
        w: Window,
        page: Option<&str>,
    ) -> Result<(Url, Option<Value>), url::ParseError> {
        let op = if self.rollup() {
            "dailyRollUp"
        } else {
            "reconcile"
        };
        let mut url = Url::parse(&format!(
            "https://health.googleapis.com/v4/users/me/dataTypes/{}/dataPoints:{op}",
            self.name()
        ))?;
        if self.rollup() {
            let mut body = json!({"dataSourceFamily":WEARABLES,"range":{"start":civil(w.start),"end":civil(w.end)},"windowSizeDays":1});
            if let Some(next) = page {
                body["pageToken"] = json!(next)
            }
            return Ok((url, Some(body)));
        }
        let field = match self {
            Sleep => "sleep.interval.civil_end_time".into(),
            Exercise => "exercise.interval.civil_start_time".into(),
            _ => format!("{}.date", self.name().replace('-', "_")),
        };
        let filter = format!(r#"{field} >= "{}" AND {field} < "{}""#, w.start, w.end);
        url.query_pairs_mut()
            .append_pair("dataSourceFamily", WEARABLES)
            .append_pair("filter", &filter);
        if let Some(next) = page {
            url.query_pairs_mut().append_pair("pageToken", next);
        }
        Ok((url, None))
    }
    pub fn project(self, row: &Value) -> Option<Value> {
        let v = row.get(self.field())?.as_object()?;
        let get = |k: &str| v.get(k).unwrap_or(&Value::Null);
        let day = if self.rollup() {
            date(&row["civilStartTime"]["date"])?
        } else if matches!(self, Exercise | Sleep) {
            String::new()
        } else {
            date(get("date"))?
        };
        Some(match self {
            Steps => json!({"date":day,"steps":number(get("countSum"))}),
            Distance => json!({"date":day,"millimeters":number(get("millimetersSum"))}),
            Heart => {
                json!({"date":day,"mean_bpm":number(get("beatsPerMinuteAvg")),"min_bpm":number(get("beatsPerMinuteMin")),"max_bpm":number(get("beatsPerMinuteMax"))})
            }
            Rest => json!({"date":day,"bpm":number(get("beatsPerMinute"))}),
            Hrv => {
                json!({"date":day,"rmssd_ms":number(get("averageHeartRateVariabilityMilliseconds"))})
            }
            Oxygen => json!({"date":day,"mean_percent":number(get("averagePercentage"))}),
            Respiration => json!({"date":day,"breaths_per_minute":number(get("breathsPerMinute"))}),
            Sleep => {
                let summary = get("summary");
                let interval = get("interval");
                let stages: Vec<_> = summary["stagesSummary"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|s| json!({"stage":s["type"].as_str(),"minutes":number(&s["minutes"])}))
                    .collect();
                json!({"start":interval["startTime"].as_str(),"end":interval["endTime"].as_str(),"end_utc_offset":interval["endUtcOffset"].as_str(),"main":get("metadata")["mainSleep"].as_bool(),"minutes_asleep":number(&summary["minutesAsleep"]),"minutes_awake":number(&summary["minutesAwake"]),"stages":stages})
            }
            Exercise => {
                json!({"type":get("exerciseType").as_str(),"start":get("interval")["startTime"].as_str(),"end":get("interval")["endTime"].as_str(),"active_duration":get("activeDuration").as_str()})
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn today() -> NaiveDate {
        "2024-03-01".parse().unwrap()
    }
    #[test]
    fn leap_day_and_exclusive_end() {
        let w = Window::parse(today(), "sleep", Some(2), None).unwrap();
        assert_eq!(w.start.to_string(), "2024-02-29");
        assert_eq!(w.end.to_string(), "2024-03-02");
        let (url, body) = Sleep.request(w, Some("a&b")).unwrap();
        assert!(body.is_none());
        let params: std::collections::HashMap<_, _> = url.query_pairs().collect();
        assert_eq!(
            params["filter"],
            r#"sleep.interval.civil_end_time >= "2024-02-29" AND sleep.interval.civil_end_time < "2024-03-02""#
        );
        assert_eq!(params["pageToken"], "a&b");
        assert_eq!(params["dataSourceFamily"], WEARABLES);
    }
    #[test]
    fn bounded_windows() {
        for n in [0, 31, u64::MAX] {
            assert!(Window::parse(today(), "steps", Some(n), None).is_none())
        }
        assert!(Window::parse(today(), "steps", None, Some("2024-03-02")).is_none());
        let w = Window::parse(today(), "heart-rate", Some(30), None).unwrap();
        let chunks = w.chunks(Heart);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].end, chunks[1].start);
        assert_eq!(chunks[2].end, w.end);
    }
    #[test]
    fn no_identifiers_or_notes() {
        let v = json!({"exercise":{"exerciseType":"BIKING","notes":"private","displayName":"private","interval":{"startTime":"now"}},"dataPointName":"private","device":"private"});
        let out = Exercise.project(&v).unwrap();
        assert!(!out.to_string().contains("private"));
        assert_eq!(out["type"], "BIKING");
    }
    #[test]
    fn steps_preserve_zero_and_missing() {
        let mut row = json!({"civilStartTime":{"date":{"year":2026,"month":1,"day":2}},"steps":{"countSum":"0"}});
        assert_eq!(Steps.project(&row).unwrap()["steps"], 0);
        row["steps"] = json!({});
        assert!(Steps.project(&row).unwrap()["steps"].is_null());
        assert!(Steps.project(&Value::Null).is_none());
    }
    #[test]
    fn supported_routes_are_fixed() {
        for &name in METRICS {
            assert!(signals(name).is_some())
        }
        assert!(signals("../users/me").is_none());
        assert!(signals("profile").is_none())
    }
}

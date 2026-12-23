//! Preferences entered by the owner and the independent permissions on a key.
//! Project fields explicitly. Never serialize a vault or an agent into an API response.
use crate::health::{METRICS, Signal, signals};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub routine: String,
    pub goals: String,
    pub age: Option<u8>,
    pub height_cm: Option<u16>,
    pub weight_kg: Option<f64>,
}
impl Profile {
    pub fn parse(fields: &BTreeMap<String, String>) -> Option<Self> {
        let text = |key: &str, limit: usize| {
            let s = fields.get(key)?.trim().replace("\r\n", "\n");
            (s.chars().count() <= limit && !s.chars().any(|c| c.is_control() && c != '\n'))
                .then_some(s)
        };
        let number = |key: &str, max: f64, step: f64| {
            let s = fields.get(key)?.trim();
            if s.is_empty() {
                return Some(None);
            }
            let n = s.parse::<f64>().ok()?;
            (n >= step && n <= max && (n / step - (n / step).round()).abs() < 1e-8)
                .then_some(Some(n))
        };
        Some(Self {
            name: text("display_name", 60)?,
            routine: text("routine", 400)?,
            goals: text("goals", 400)?,
            age: number("age", 130., 1.)?.map(|n| n as u8),
            height_cm: number("height_cm", 300., 1.)?.map(|n| n as u16),
            weight_kg: number("weight_kg", 1000., 0.1)?,
        })
    }

    pub fn project(&self, a: Access, offset: i32) -> Value {
        let mut data = json!({});
        if a.about {
            data["utc_offset_minutes"] = json!(offset);
            if !self.name.is_empty() {
                data["name"] = json!(self.name);
            }
            if !self.routine.is_empty() {
                data["routine"] = json!(self.routine);
            }
        }
        if a.goals && !self.goals.is_empty() {
            data["goals"] = json!(self.goals);
        }
        if a.body {
            if let Some(v) = self.age {
                data["age_years"] = json!(v)
            }
            if let Some(v) = self.height_cm {
                data["height_cm"] = json!(v)
            }
            if let Some(v) = self.weight_kg {
                data["weight_kg"] = json!(v)
            }
        }
        data
    }
}

#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Access {
    pub about: bool,
    pub body: bool,
    pub goals: bool,
    pub daily: bool,
    pub baseline: bool,
    pub sleep: bool,
    pub activity: bool,
    pub vitals: bool,
}
impl Access {
    // Older keys keep their existing wearable access. New fields are opt-in.
    pub fn readings() -> Self {
        Self {
            daily: true,
            sleep: true,
            activity: true,
            vitals: true,
            ..Self::default()
        }
    }
    pub fn parse(fields: &BTreeMap<String, String>, prefix: &str) -> Option<Self> {
        let on = |n: &str| {
            fields
                .get(&format!("{prefix}{n}"))
                .is_some_and(|s| s == "yes")
        };
        // Marker distinguishes an intentionally unchecked group from a stale page.
        on("access").then(|| Self {
            about: on("about"),
            body: on("body"),
            goals: on("goals"),
            daily: on("daily"),
            baseline: on("baseline"),
            sleep: on("sleep"),
            activity: on("activity"),
            vitals: on("vitals"),
        })
    }
    pub fn profile(self) -> bool {
        self.about || self.body || self.goals
    }
    pub fn categories(self) -> bool {
        self.sleep || self.activity || self.vitals
    }
    pub fn comparisons(self) -> bool {
        self.baseline && self.categories()
    }
    pub fn readings_enabled(self) -> bool {
        self.daily && self.categories()
    }
    pub fn allowed(self, s: Signal) -> bool {
        use Signal::*;
        match s {
            Sleep => self.sleep,
            Steps | Distance | Exercise => self.activity,
            Heart | Rest | Hrv | Oxygen | Respiration => self.vitals,
        }
    }
    pub fn metrics(self) -> Vec<&'static str> {
        METRICS
            .iter()
            .copied()
            .filter(|m| self.permits(m))
            .collect()
    }
    pub fn permits(self, metric: &str) -> bool {
        match metric {
            "profile" => self.profile(),
            "baseline" | "insights" => self.comparisons(),
            _ => {
                self.daily && signals(metric).is_some_and(|ss| ss.iter().any(|s| self.allowed(*s)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        protocol::{Action, rpc},
        vault::Vault,
    };
    #[test]
    fn legacy_vault_preserves_access_without_adding_context() {
        let mut v = Vault {
            refresh: "test".into(),
            ..Default::default()
        };
        let token = v.issue("Muse", "Muse", 0, Access::readings()).unwrap();
        let mut old = serde_json::to_value(&v).unwrap();
        let mut agents = old
            .as_object_mut()
            .unwrap()
            .remove("scoped_agents")
            .unwrap();
        agents[0].as_object_mut().unwrap().remove("access");
        old["agents"] = agents;
        old.as_object_mut().unwrap().remove("profile");
        let imported: Vault = serde_json::from_value(old).unwrap();
        let a = imported
            .authorize(&format!("Bearer {token}"))
            .unwrap()
            .access;
        assert_eq!(a.metrics(), METRICS);
        assert!(!a.profile() && !a.comparisons());
        let upgraded = serde_json::to_value(&imported).unwrap();
        assert!(upgraded.get("agents").is_none());
        assert!(upgraded["scoped_agents"][0]["access"]["daily"] == true);
    }

    fn fields() -> BTreeMap<String, String> {
        [
            ("display_name", "Example"),
            ("routine", "Morning walk"),
            ("goals", "Walk daily"),
            ("age", "30"),
            ("height_cm", "179"),
            ("weight_kg", "80.5"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect()
    }
    #[test]
    fn profile_rejects_invalid_numbers_and_oversized_text() {
        for (k, v) in [
            ("age", "31.5"),
            ("weight_kg", "NaN"),
            ("weight_kg", "0"),
            ("height_cm", "-1"),
            ("display_name", "A\0B"),
            ("goals", &"a".repeat(401)),
        ] {
            let mut f = fields();
            f.insert(k.into(), v.into());
            assert!(Profile::parse(&f).is_none());
        }
        let mut f = fields();
        f.values_mut().for_each(String::clear);
        assert_eq!(
            Profile::parse(&f).unwrap().project(
                Access {
                    body: true,
                    goals: true,
                    ..Default::default()
                },
                60
            ),
            json!({})
        );
    }

    #[test]
    fn only_selected_fields_are_projected() {
        let p = Profile::parse(&fields()).unwrap();
        let project = |a| p.project(a, 90);
        assert_eq!(project(Access::readings()), json!({}));
        assert_eq!(
            project(Access {
                goals: true,
                ..Default::default()
            }),
            json!({"goals":"Walk daily"})
        );
        assert_eq!(
            project(Access {
                about: true,
                ..Default::default()
            }),
            json!({"name":"Example","routine":"Morning walk","utc_offset_minutes":90})
        );
        assert_eq!(
            project(Access {
                body: true,
                ..Default::default()
            }),
            json!({"age_years":30,"height_cm":179,"weight_kg":80.5})
        );
    }

    #[test]
    fn scope_checks_apply_to_discovery_and_direct_calls() {
        let list = |a| {
            let Action::Reply(v) = rpc(&json!({"jsonrpc":"2.0","method":"tools/list","id":1}), a)
            else {
                panic!()
            };
            v["result"]["tools"]
                .as_array()
                .unwrap()
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let call = |a, name, args| {
            matches!(
                rpc(
                    &json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":name,"arguments":args},"id":1}),
                    a
                ),
                Action::Read { .. }
            )
        };
        let only = Access {
            sleep: true,
            baseline: true,
            ..Default::default()
        };
        assert_eq!(list(only), ["get_baseline", "get_insights"]);
        assert!(!call(only, "get_health", json!({"metric":"sleep"})));
        assert!(!call(only, "get_baseline", json!({"until":"2024-01-01"})));
        assert!(!call(only, "get_profile", json!({})));
        assert!(call(only, "get_insights", json!({})));
        let daily = Access {
            sleep: true,
            daily: true,
            ..Default::default()
        };
        assert_eq!(list(daily), ["get_health"]);
        assert!(!daily.permits("steps") && !daily.permits("heart-rate"));
        assert_eq!(
            signals("summary")
                .unwrap()
                .iter()
                .copied()
                .filter(|s| daily.allowed(*s))
                .collect::<Vec<_>>(),
            [Signal::Sleep]
        );
        assert!(list(Access::default()).is_empty());
        assert_eq!(
            list(Access {
                goals: true,
                ..Default::default()
            }),
            ["get_profile"]
        );
    }
    #[test]
    fn form_controls_are_separate_per_key() {
        let map = [
            ("0-access", "yes"),
            ("0-daily", "yes"),
            ("0-sleep", "yes"),
            ("1-access", "yes"),
            ("1-goals", "yes"),
            ("2-access", "yes"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        let a = Access::parse(&map, "0-").unwrap();
        assert!(a.permits("sleep") && !a.profile());
        let b = Access::parse(&map, "1-").unwrap();
        assert!(b.goals && !b.permits("sleep"));
        assert_eq!(Access::parse(&map, "2-"), Some(Access::default()));
        assert_eq!(Access::parse(&map, "3-"), None);
    }
}

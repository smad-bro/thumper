//! Independent read permissions for each connection.
//! Project fields explicitly. Never serialize a vault or an agent into an API response.
use crate::health::{METRICS, Signal, signals};
use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Access {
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
            daily: on("daily"),
            baseline: on("baseline"),
            sleep: on("sleep"),
            activity: on("activity"),
            vitals: on("vitals"),
        })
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
    use serde_json::json;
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

        let imported: Vault = serde_json::from_value(old).unwrap();
        let a = imported
            .authorize(&format!("Bearer {token}"))
            .unwrap()
            .access;
        assert_eq!(a.metrics(), METRICS);
        assert!(!a.comparisons());
        let upgraded = serde_json::to_value(&imported).unwrap();
        assert!(upgraded.get("agents").is_none());
        assert!(upgraded["scoped_agents"][0]["access"]["daily"] == true);
    }

    #[test]
    fn old_profile_data_and_grants_are_ignored_without_widening_access() {
        let mut v = Vault {
            refresh: "test".into(),
            ..Default::default()
        };
        v.issue("Legacy", "MCP", 0, Access::default()).unwrap();
        let mut old = serde_json::to_value(v).unwrap();
        old["profile"] = json!({"name":"sensitive"});
        old["profile_updated"] = json!(123);
        old["scoped_agents"][0]["access"]["goals"] = json!(true);
        let upgraded: Vault = serde_json::from_value(old).unwrap();
        let access = upgraded.agents[0].access;
        assert_eq!(access, Access::default());
        assert!(!access.permits("profile"));
        let stored = serde_json::to_string(&upgraded).unwrap();
        for retired in ["sensitive", "profile", "goals"] {
            assert!(!stored.contains(retired));
        }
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
    }
    #[test]
    fn form_controls_are_separate_per_key() {
        let map = [
            ("0-access", "yes"),
            ("0-daily", "yes"),
            ("0-sleep", "yes"),
            ("1-access", "yes"),
            ("1-activity", "yes"),
            ("1-daily", "yes"),
            ("2-access", "yes"),
        ]
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
        let a = Access::parse(&map, "0-").unwrap();
        assert!(a.permits("sleep") && !a.permits("steps"));
        let b = Access::parse(&map, "1-").unwrap();
        assert!(b.permits("steps") && !b.permits("sleep"));
        assert_eq!(Access::parse(&map, "2-"), Some(Access::default()));
        assert_eq!(Access::parse(&map, "3-"), None);
    }
}

use super::*;
use crate::sharing::Access;

pub(super) fn permissions(prefix: &str, a: Access) -> Markup {
    html! {
    div class="grants" {
        input type="hidden" name=(format!("{prefix}access")) value="yes";
        @for (title, options) in [
            ("Health access",vec![("daily","Daily readings",a.daily),("baseline","Baseline & changes",a.baseline)]),
            ("Include",vec![("sleep","Sleep",a.sleep),("activity","Activity",a.activity),("vitals","Heart & vitals",a.vitals)])
        ] {
            fieldset {
                legend{(title)}
                div class="options"{
                @for (key,label,enabled) in options {
                    label {input type="checkbox" name=(format!("{prefix}{key}")) value="yes" checked[enabled];(label)}
                }}
            }
        }
    }}
}

pub(super) fn guide() -> Markup {
    html! {details class="guide"{
        summary{"What gets shared?"}
        p{b{"Daily readings"}" include history for the selected categories. An agent can calculate its own averages from those readings."}
        p{b{"Baseline & changes"}" shares yesterday’s values and compares them with the median of the previous 28 days. Each metric needs at least 7 days of data."}
        p{"Thumper uses main sleep duration, daily steps, resting heart rate and HRV for comparisons. Daily activity also includes distance and workouts. Vitals include heart rate, oxygen and breathing rate."}
        p{"Clear both health options or all categories to stop sharing wearable data. Agents may keep earlier results."}
    }}
}
pub(super) fn summary(a: Access) -> String {
    let mut items = vec![];
    if a.readings_enabled() {
        items.push("Readings")
    }
    if a.comparisons() {
        items.push("Baseline")
    }
    if a.readings_enabled() || a.comparisons() {
        match (a.sleep, a.activity, a.vitals) {
            (true, true, true) => items.push("All categories"),
            (sleep, activity, vitals) => {
                if sleep {
                    items.push("Sleep")
                }
                if activity {
                    items.push("Activity")
                }
                if vitals {
                    items.push("Heart & vitals")
                }
            }
        }
    }
    if items.is_empty() {
        "No access".into()
    } else {
        items.join(" · ")
    }
}

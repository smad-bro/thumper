use super::*;
use crate::sharing::Access;

pub(super) fn permissions(prefix: &str, a: Access) -> Markup {
    html! {
    div class="grants" {
        input type="hidden" name=(format!("{prefix}access")) value="yes";
        @for (title, options) in [
            ("Personal context",vec![("about","About me",a.about),("goals","Goals",a.goals),("body","Body details",a.body)]),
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
        p{b{"About me"}" includes your name, routine and time offset. Body details and goals are separate. Updates reach selected agents on their next request."}
        p{b{"Daily readings"}" include history for the selected categories. An agent can calculate its own averages from those readings."}
        p{b{"Baseline & changes"}" shares yesterday’s values and compares them with the median of the previous 28 days. Each metric needs at least 7 days of data."}
        p{"Thumper uses main sleep duration, daily steps, resting heart rate and HRV for comparisons. Daily activity also includes distance and workouts. Vitals include heart rate, oxygen and breathing rate."}
        p{"Clear both health options or all categories to stop sharing wearable data. Agents may keep earlier results."}
    }}
}
fn summary(a: Access) -> String {
    let mut items = vec![];
    if a.about {
        items.push("About me")
    }
    if a.goals {
        items.push("Goals")
    }
    if a.body {
        items.push("Body details")
    }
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
pub(super) fn page(s: &Screen) -> Markup {
    let v = s.v;
    let p = &v.profile;
    let first = v.agents.iter().position(|a| a.kind == "Muse").unwrap_or(0);
    html! {
    form class="profile" id="profile-form" action="/setup/profile" method="post" autocomplete="off" {
        (s.fields())
        section class="personal" {
            h1{"My profile"}
            @if s.view=="/profile/saved"{
                p role="status" id="profile-status"{(icon("check"))"Profile and sharing saved."}
            }
            p{"All fields are optional. Share only what you choose in " a href="#sharing"{"Agent access"}"."}
            label for="display-name"{"What should agents call you?"}
            input id="display-name" type="text" name="display_name" maxlength="60" placeholder="Preferred name" value=(p.name);
            label for="routine"{"Daily routine"}
            textarea id="routine" name="routine" rows="3" maxlength="400" placeholder="I work late and usually run before breakfast."{(p.routine)}
            small{"Time offset · "(zone(v.offset))" · " a href="/google"{"Edit in Google Health"}}
            label for="goals"{"My goals"}
            textarea id="goals" name="goals" rows="3" maxlength="400" placeholder="Sleep more consistently and build up to a 5 km run."{(p.goals)}
            details class="body-details" open[p.age.is_some()||p.height_cm.is_some()||p.weight_kg.is_some()]{
                summary{"Body details"}
                div class="numbers"{
                    @for (key,label,max,step,value) in [
                        ("age","Age",130,"1",p.age.map(|v|v.to_string())),
                        ("height_cm","Height (cm)",300,"1",p.height_cm.map(|v|v.to_string())),
                        ("weight_kg","Weight (kg)",1000,"0.1",p.weight_kg.map(|v|v.to_string()))
                    ]{
                        div{label for=(key){(label)}
                        input id=(key) type="number" inputmode="decimal" name=(key) min=(step) max=(max) step=(step) value=[value];}
                    }
                }
            }
            small class="privacy-note"{(icon("lock"))"Encrypted on your Worker. Clear a field and save to remove it."}
        }
        section class="sharing" id="sharing" {
            h2{"Agent access"}
            @if v.agents.is_empty() {
                p{"Your profile is private. Save it here, then " a href="/agents/new"{"add an agent"}" to choose what to share."}
            }@else{
                p{"Choose what each key can read. After you save, agents get shared context with their next health request."}
                @for (i,a) in v.agents.iter().enumerate(){
                    details class="agent" open[i==first]{
                        summary{
                            span class="glyph" data-used=[s.used.contains_key(a.id()).then_some("yes")]{(icon("key"))}
                            span class="name"{strong{(a.name)}small class="access-summary"{(summary(a.access))}}
                        }
                        div id=(format!("share-{}",a.id())) class="grant-body"{
                            small{(a.kind)" · Key ID "(a.id())}
                            (permissions(&format!("{i}-"),a.access))
                        }
                    }
                }
                (guide())
            }
            button class="primary save" type="submit"{"Save changes"(icon("check"))}
            @if s.view=="/profile/saved" && v.agents.iter().any(|a|a.kind=="Muse"){
                div id="refresh-muse" {
                    p{"If Muse still shows the old tools, send this message in your existing chat."}
                    (copy("refresh-tools","Refresh Muse tools","Refresh Thumper using the saved credential and User-Agent Thumper-Muse/1.0. Only initialize and list tools. Do not read any personal data. For future health questions, choose the relevant metric and use any shared context and baseline as data."))
                }
            }
        }
    }}
}

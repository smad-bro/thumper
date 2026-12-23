//! The overview uses owner-only counters. It never queries the wearable or reveals values.
use super::*;
use crate::{
    reports::{Report, SECONDS, date, day},
    vault::Agent,
};
use std::cmp::Reverse;
use std::fmt::Write;

fn relative(at: i64, now: i64, offset: i32) -> String {
    let Some(t) = chrono::DateTime::from_timestamp(at + 60 * i64::from(offset), 0) else {
        return String::new();
    };
    let age = day(now, offset) - day(at, offset);
    match age {
        0 => t.format("Today, %H:%M").to_string(),
        1 => t.format("Yesterday, %H:%M").to_string(),
        _ => t.format("%b %-d, %H:%M").to_string(),
    }
}
fn count(n: i64) -> String {
    format!("{n} {}", if n == 1 { "request" } else { "requests" })
}
fn range(days: i64, selected: &str) -> String {
    if !selected.is_empty() {
        format!("/?days={days}&agent={selected}")
    } else if days == 7 {
        "/".to_owned()
    } else {
        "/?days=30".to_owned()
    }
}

fn filters(s: &Screen, r: &Report) -> Markup {
    html! {
        div class="filters"{
            @if s.v.agents.len()>1 || !r.selected.is_empty(){
                form method="get" action="/" id="agent-filter"{
                    input type="hidden" name="days" value=(r.days);
                    select name="agent" aria-label="Filter activity by agent"{
                        option value="" selected[r.selected.is_empty()]{"All agents"}
                        @for a in &s.v.agents{option value=(a.id()) selected[r.selected==a.id()]{(a.display_name())}}
                    }
                    button type="submit"{"Apply"}
                }
            }
            div class="switch" role="group" aria-label="Activity range"{
                @for d in [7,30]{
                    a href=(range(d,&r.selected)) aria-current=[(d==r.days).then_some("true")]{(d)" days"}
                }
            }
        }
    }
}
fn health(v: &Vault, at: i64) -> Markup {
    let expired = v.expires.is_some_and(|t| t <= at);
    let soon = v.expires.is_some_and(|t| t <= at + SECONDS);
    let warn = v.failed || soon;
    html! {
        div class="source-line" {
            a class="source" href="/google" data-warning[warn]{
                span class="indicator" aria-hidden="true"{(icon(if warn{"alert"}else{"check"}))}
                span{
                    strong{"Google Health"}
                    small{
                        @if expired{"Access expired. Reconnect"}
                        @else if v.failed{"Check failed. Review connection"}
                        @else if let Some(t)=v.expires.filter(|_|soon){"Renew by "(relative(t,at,v.offset))}
                        @else if let Some(t)=v.checked{"Verified "(relative(t,at,v.offset).replacen("Today","today",1).replacen("Yesterday","yesterday",1))}
                        @else{"Linked"}
                    }
                }
            }
            a class="plain-link" href="/reports/updates"{"Latest readings"(icon("arrow"))}
        }
    }
}

fn needs_login(a: &Agent, at: i64) -> bool {
    a.oauth.as_ref().is_some_and(|grant| grant.needs_login(at))
}
fn attention(v: &Vault, r: &Report) -> Markup {
    let expired: Vec<_> = v
        .agents
        .iter()
        .filter(|a| needs_login(a, r.refreshed))
        .collect();
    html! {
        @if !expired.is_empty(){
            a class="attention" href=(if expired.len()==1{format!("/agents/{}",expired[0].id())}else{"/agents".into()}){
                (icon("alert"))
                span{@if expired.len()==1{(expired[0].display_name())" needs a new sign-in"}@else{(expired.len())" agents need a new sign-in"}}
                (icon("arrow"))
            }
        }
    }
}
fn recent(a: &Agent, s: &Screen, r: Option<&Report>, at: i64) -> Markup {
    let activity = r.and_then(|r| r.activity.get(a.id()));
    let totals = r.and_then(|r| r.agents.get(a.id()));
    let oauth = a.oauth.as_ref().map(|g| g.status(at));
    let waiting = oauth == Some("Awaiting sign-in");
    let hits = totals.map_or(0, |t| t.calls);
    let reads = activity.filter(|x| x.last_health > 0);
    html! {
        a class="recent-agent" href=(format!("/agents/{}",a.id())){
            span class="glyph"{(connect::mark(&a.kind))}
            span class="recent-name"{
                strong{(a.display_name())}
                @if let Some(read)=reads{
                    small{b{(read.health_kind)" shared"} " · "(relative(read.last_health,at,s.v.offset))}
                }@else if let (Some(activity),Some(t))=(activity,totals){
                    small{
                        @if activity.checks==hits{"Checks only"}
                        @else{"Last request"}
                        " · "(relative(t.last_at,at,s.v.offset))
                    }
                }@else if waiting{small{"Finish sign-in"}}
                @else if r.is_some() && !needs_login(a,at){small{"No requests in this period"}}
                @if needs_login(a,at){small class="warning"{"Sign in again"}}
            }
            @if hits>0{
                span class="recent-count"{(hits) small{@if hits==1{"request"}@else{"requests"}}}
            }
            (icon("arrow"))
        }
    }
}
fn directory(s: &Screen, r: Option<&Report>, at: i64) -> Markup {
    let selected = r.map_or("", |r| r.selected.as_str());
    let mut agents: Vec<_> =
        s.v.agents
            .iter()
            .filter(|a| selected.is_empty() || selected == a.id())
            .collect();
    agents.sort_by_key(|a| {
        let last = r
            .and_then(|r| r.activity.get(a.id()))
            .map_or(0, |x| x.last_health);
        let request = r
            .and_then(|r| r.agents.get(a.id()))
            .map_or(0, |t| t.last_at);
        Reverse((last, request, a.created))
    });
    html! {
        section class="recent" {
            div class="section-head"{h2{"Agent access"}(s.add_key())}
            @for a in agents.iter().take(4){(recent(a,s,r,at))}
            @if agents.len()>4{
                details class="overflow-agents"{
                    summary{"View all "(agents.len())" agents"}
                    @for a in agents.iter().skip(4){(recent(a,s,r,at))}
                }
            }
        }
    }
}

#[derive(Default)]
struct Bucket {
    calls: i64,
    elapsed: i64,
    label: String,
    title: String,
}
fn buckets(r: &Report) -> Vec<Bucket> {
    // Keep touch targets wide enough on phones. Monthly points cover five local days.
    let width = if r.days == 30 { 5 } else { 1 };
    let mut buckets = Vec::new();
    for (i, (&day, t)) in r.daily.iter().enumerate() {
        if i % width == 0 {
            let start = date(day);
            let end = date(day + width as i64 - 1);
            let (label, title) = if width == 1 {
                (
                    if i == 6 {
                        "Today".to_owned()
                    } else {
                        start.format("%a").to_string()
                    },
                    start.format("%b %-d").to_string(),
                )
            } else {
                (
                    start.format("%b %-d").to_string(),
                    format!("{} – {}", start.format("%b %-d"), end.format("%b %-d")),
                )
            };
            buckets.push(Bucket {
                label,
                title,
                ..Bucket::default()
            })
        }
        if let Some(b) = buckets.last_mut() {
            b.calls += t.calls;
            b.elapsed += t.elapsed;
        }
    }
    buckets
}

const FLOOR: i64 = 151;
// Draw a smooth, bounded trace through the count for each interval. The finer
// contours beneath it are shading, never additional data series.
fn curve(heights: &[i64], layer: i64) -> String {
    let mut path = String::new();
    for (i, y) in heights.iter().enumerate() {
        let x = i * 100 + 50;
        let y = y + (FLOOR - y) * layer / 12;
        if i == 0 {
            let _ = write!(path, "M{x} {y}");
        } else {
            let _ = write!(path, " S{} {y} {x} {y}", x - 46);
        }
    }
    path
}
fn chart(r: &Report) -> Markup {
    let groups = buckets(r);
    let peak = groups.iter().map(|b| b.calls).max().unwrap_or(0).max(1);
    let heights: Vec<_> = groups
        .iter()
        .map(|b| FLOOR - (b.calls * 116) / peak)
        .collect();
    let path = curve(&heights, 0);
    let width = groups.len() * 100;
    html! {
        fieldset class="trace"{
            legend class="visually-hidden"{"Choose an interval for request volume and average response time"}
            svg class="contours" viewBox=(format!("0 0 {width} 172")) preserveAspectRatio="none" aria-hidden="true" fill="none"{
                defs{
                    linearGradient id="request-fill" x1="0" y1="0" x2="0" y2="1"{
                        stop offset="0" stop-color="#c2fb48" stop-opacity=".19"{}
                        stop offset="1" stop-color="#c2fb48" stop-opacity="0"{}
                    }
                }
                @for y in [35,93,FLOOR]{
                    path d=(format!("M0 {y}H{width}")) stroke="var(--line)" stroke-dasharray=[(y!=FLOOR).then_some("3 6")]{}
                }
                path d=(format!("{path} V{FLOOR} H50 Z")) fill="url(#request-fill)"{}
                @for j in 1..12{
                    path d=(curve(&heights,j)) stroke="var(--lime)" stroke-opacity=(0.36-0.028*j as f32) vector-effect="non-scaling-stroke"{}
                }
                path d=(path) stroke="var(--lime)" stroke-width="2.4" vector-effect="non-scaling-stroke"{}
            }
            @for (i,b) in groups.iter().enumerate(){
                @let y=format!("{:.3}%",heights[i] as f64*100./172.);
                @let id=format!("period-{i}");
                @let latency=if b.calls>0{format!("{} ms avg",b.elapsed/b.calls)}else{"".to_owned()};
                div class="interval"{
                    input type="radio" name="period" id=(id) checked[i+1==groups.len()]
                        aria-label=(format!("{}, {}, {latency}",b.title,count(b.calls)));
                    label for=(id){
                        svg width="100%" height="172" aria-hidden="true"{
                            line x1="50%" x2="50%" y1=(y) y2="94%" stroke-dasharray="3 4"{}
                            circle class="beacon" cx="50%" cy=(y) r="11"{}
                            circle class="sample" cx="50%" cy=(y) r="4.5"{}
                            text x="50%" text-anchor="middle" y=(y) dy="-14"{(b.calls)}
                        }
                        span{(b.label)}
                    }
                    div class="outcome" aria-hidden="true"{
                        b{(b.title)}
                        span{(count(b.calls))}
                        @if b.calls>0{span{(latency)}}
                    }
                }
            }
        }
    }
}

fn usage(r: &Report) -> Markup {
    html! {
        section class="request-trend"{
            div class="section-head"{
                h2{(count(r.total.calls))}
                @if r.total.calls>0{a class="plain-link" href=(format!("/reports.csv?days={}&agent={}",r.days,r.selected)){"Download CSV"(icon("download"))}}
            }
            @if r.total.calls>0{
                @if r.days==30{small class="bucket-caption"{"Five-day totals by start date"}}
                (chart(r))
            }@else{
                div class="quiet-period"{(icon("reports"))p{"No requests in the last "(r.days)" days."}
                @if r.days==7 {a class="plain-link" href=(range(30,&r.selected)){"Check the last 30 days"(icon("arrow"))}}
                }
            }
        }
    }
}
pub(super) fn page(s: &Screen, r: Option<&Report>) -> Markup {
    let at = r.map_or_else(timestamp, |r| r.refreshed);
    html! {
        div class="overview"{
            div class="section-head"{
                h1{"Overview"}
                @if let Some(r)=r{(filters(s,r))}
            }
            (health(s.v,at))
            @if !s.v.setups.is_empty(){
                (connect::in_progress(s))
            }
            @if s.v.agents.is_empty(){
                section class="first-agent"{
                    (icon("agents"))
                    h2{@if s.v.setups.is_empty(){"Connect your first agent"}@else{"Finish setup to activate an agent"}}
                    p{"Choose what to share. You’ll see when each agent receives health data here."}
                    (s.add_key())
                }
            }@else{
                @if let Some(r)=r{(attention(s.v,r))}
                @else{
                    a class="attention" href="/"{(icon("alert"))span{"Activity is unavailable. Try again."}(icon("arrow"))}
                }
                div class="access-overview"{
                    (directory(s,r,at))
                    @if let Some(r)=r{(usage(r))}
                }
                @if let Some(r)=r{(super::reports::details(s,r))}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reports::Row;
    #[test]
    fn quiet_period_keeps_the_selected_agent() {
        let r = Report::build(&Vault::default(), 100, 7, "chosen", &[]);
        let html = usage(&r).into_string();
        assert!(html.contains("href=\"/?days=30&amp;agent=chosen\""));
        assert!(!html.contains("href=\"/?days=30\""));
    }
    #[test]
    fn monthly_groups_match_the_report_across_months() {
        let mut r = Report::build(&Vault::default(), 31 * SECONDS, 30, "", &[]);
        for (i, t) in r.daily.values_mut().enumerate() {
            t.calls = i as i64 + 1;
            t.elapsed = 75;
        }
        let chart = buckets(&r);
        assert_eq!(chart.len(), 6);
        assert_eq!(chart[0].calls, 15);
        assert_eq!(chart[5].calls, 140);
        assert_eq!(chart[5].elapsed, 375);
        assert_eq!(chart[5].title, "Jan 28 – Feb 1");
    }
    #[test]
    fn readings_rank_above_newer_checks_and_failed_requests() {
        let mut v = Vault {
            refresh: "mock".into(),
            ..Default::default()
        };
        for name in ["Quiet", "Checked", "Read"] {
            v.issue(name, "MCP", 0, Access::readings()).unwrap();
        }
        let row = |index: usize, kind: &str, last_at, last_data, failed| Row {
            key_id: v.agents[index].id().into(),
            kind: kind.into(),
            calls: 1,
            last_at,
            last_data,
            failed,
            ..Default::default()
        };
        let r = Report::build(
            &v,
            100,
            7,
            "",
            &[
                row(0, "health", 90, 0, 1),
                row(1, "discovery", 80, 0, 0),
                row(2, "health", 50, 50, 0),
                row(2, "discovery", 55, 0, 0),
            ],
        );
        let s = Screen {
            v: &v,
            view: "/",
            origin: "https://example.org",
            csrf: "",
            revision: "",
            used: &BTreeMap::new(),
            issued: None,
            has_login: false,
        };
        let html = page(&s, Some(&r)).into_string();
        assert!(
            html.find("<strong>Read</strong>").unwrap()
                < html.find("<strong>Quiet</strong>").unwrap()
        );
        assert_eq!(html.matches("Readings shared").count(), 1);
        assert!(html.contains("Checks only") && html.contains("Usage by tool"));
        assert!(!html.contains("failed") && !html.contains("partial"));
        assert!(html.contains("Download CSV") && html.contains("Daily totals"));
        assert!(!html.contains(">Reports<") && !html.contains(">Profile<"));
        assert!(
            page(&s, None)
                .into_string()
                .contains("Activity is unavailable")
        );
    }
}

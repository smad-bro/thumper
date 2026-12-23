use super::*;
use crate::reports::{KINDS, Report, Totals, date};

fn stamp(label: &str, time: Option<i64>, offset: i32, empty: &str) -> Markup {
    html! {div class="stamp"{span{(label)}
        @if let Some(t)=time.filter(|t|*t>0){b{(when(t,offset))}}@else{span class="muted"{(empty)}}
    }}
}

fn updates(s: &Screen, r: &Report) -> Markup {
    let v = s.v;
    let offset = v.offset;
    html! {
    div class="split"{
        section{
            div class="section-head"{
                h2{"Latest readings"}
                form action="/setup/latest" method="post"{(s.fields())
                    button class="primary" data-wait="Checking…"{"Check now"(icon("refresh"))}
                }
            }
            @if let Some(check)=&r.freshness{
                small{"Checked "(when(check.refreshed,offset))" · "(zone(offset))}
                div class="readings"{
                @for (name,result) in &check.readings{
                    div class="reading"{
                        span{(name)}
                        @match result{
                            Ok(Some(point))=>{b{(point.value)}small{(point.day.format("%b %-d"))}},
                            Ok(None)=>{small{"No recent data"}},
                            Err(code)=>{small class="warning"{@match *code{
                                "scope_or_api_denied"=>{"Permission needed"},
                                "google_rate_limited"=>{"Try later"},
                                _=>{"Unavailable"}
                            }}}
                        }
                    }
                }}
                small{"Newest record per metric in the past 7 days. Today may be incomplete."}
            }@else{
                p{"Check the past 7 days for the latest value and date of each metric."}
            }
            small class="privacy-note"{(icon("lock"))"Only you see this check. Readings aren’t saved."}
        }
        section{
            h2{"Last updated"}
            (stamp("Google verified",v.checked,offset,"Not verified"))
            (stamp("Profile",v.profile_updated,offset,"No recorded edits"))
            (stamp("Agent request",Some(r.total.last_at.max(s.used.values().copied().max().unwrap_or_default())),offset,"None yet"))
            (stamp("Data returned to agents",Some(r.last_read),offset,"Not recorded"))
            small class="fine-print"{(zone(offset))" · Dates reflect Google Health records. Fitbit sync time is unavailable."}
        }
    }}
}

fn chart(r: &Report) -> Markup {
    let peak = r
        .daily
        .values()
        .map(|t| t.calls)
        .max()
        .unwrap_or_default()
        .max(1);
    let step = 420. / r.days as f64;
    let w = (step * 0.61).min(27.);
    html! {
        svg class="usage-chart" viewBox="0 0 420 164" role="img" aria-label="Daily request totals. Exact counts are in Daily totals." {
            @for j in 0..=3 {
                line x1="0" x2="420" y1=(16+j*40) y2=(16+j*40) stroke="#242734" stroke-dasharray=[(j<3).then_some("3 5")]{}
            }
            @for (i,(d,t)) in r.daily.iter().enumerate(){
                @let mid=(i as f64+0.5)*step;
                @let height=120.*(t.calls as f64)/(peak as f64);
                @let day=date(*d);
                g{
                    title{(day.format("%b %-d"))" · "(t.calls)" requests, "(t.failed)" failed"}
                    @if t.calls>0{
                        rect x=(mid-w/2.) y=(136.-height) width=(w) height=(height) rx=(w.min(height)*0.35) fill=(if i+1==r.daily.len(){"#40e4cb"}else{"#c2fb48"}){}
                    }@else{circle cx=(mid) cy="136" r="2" fill="#7f8aa8"{}}
                    @if r.days==7 || i%6==2{
                        text x=(mid) y="159" fill="#a4abc2" font-size="14" text-anchor="middle"{
                            @if r.days==7{(day.format("%a"))}@else{(day.format("%-d"))}
                        }
                    }
                    @if t.calls>0 && (r.days==7 || (t.calls==peak && r.daily.values().position(|v|v.calls==peak)==Some(i))){
                        text x=(mid.clamp(15.,405.)) y=(129.-height) fill="#f0f3ff" font-size="13" text-anchor="middle"{(t.calls)}
                    }
                }
            }
        }
    }
}

fn breakdown(label: &str, t: &Totals, offset: i32) -> Markup {
    html! {details class="ledger"{
        summary{span{(label)}strong{(t.calls)}}
        (stamp("Last request",Some(t.last_at),offset,"None"))
        div class="stamp"{span{"Partial / failed"} b{(t.partial)" / "(t.failed)}}
        div class="stamp"{span{"MCP / REST"} b{(t.mcp)" / "(t.calls-t.mcp)}}
    }}
}
fn usage(s: &Screen, r: &Report) -> Markup {
    let v = s.v;
    let t = &r.total;
    let title = v
        .agents
        .iter()
        .find(|a| a.id() == r.selected)
        .map(|a| a.name.as_str())
        .unwrap_or("All agents");
    let range = |n| format!("/reports?days={n}&agent={}", r.selected);
    html! {
        div class="split"{
            section{
                div class="section-head"{
                    h2{(title)}
                    div class="switch" role="group" aria-label="Time period"{
                        @for days in [7,30]{
                            a href=(range(days)) aria-current=[(r.days==days).then_some("true")]{(days)" days"}
                        }
                    }
                }
                @if !r.selected.is_empty(){a class="back" href=(format!("/reports?days={}",r.days)){"All agents"}}
                div class="tally"{span{(t.calls)}@if t.calls==1{"request"}@else{"requests"}}
                @if let (Some((start,_)),Some((end,_)))=(r.daily.first_key_value(),r.daily.last_key_value()){
                    small{(date(*start).format("%b %-d"))" – "(date(*end).format("%b %-d"))" · "(zone(v.offset))}
                }
                (chart(r))
                @if t.calls==0{p{"New requests will appear here. Earlier totals aren’t available."}}
                div class="stats report-stats"{
                    div{small{"Completed"}strong{(t.calls-t.failed-t.partial)}}
                    div{small{"Partial"}strong{(t.partial)}}
                    div{small{"Failed"}strong{(t.failed)}}
                }
                @if t.calls>0{
                    small class="fine-print"{(t.mcp)" MCP · "(t.calls-t.mcp)" REST · "(t.elapsed/t.calls)" ms average"}
                }
                details class="ledger daily"{
                    summary{"Daily totals"}small{"Includes today. Earlier visits before reporting started aren’t counted."}
                    @for (day,row) in r.daily.iter().rev(){
                        div class="stamp"{span{(date(*day).format("%a, %b %-d"))}b{(row.calls)}}
                    }
                }
                a class="button download" href=(format!("/reports.csv?days={}&agent={}",r.days,r.selected)){"Download CSV"(icon("download"))}
            }
            section{
                h2{"By agent"}
                @if v.agents.is_empty(){p{"No agents yet."}}
                @for agent in &v.agents {
                    @let count=r.agents.get(agent.id()).map_or(0,|c|c.calls);
                    @if r.selected.is_empty() || r.selected==agent.id(){
                        a class="agent-link report-link" href=(if r.selected.is_empty(){format!("/reports?days={}&agent={}",r.days,agent.id())}else{format!("/agents/{}",agent.id())}){
                            (connect::mark(&agent.kind))
                          span class="name"{b{(agent.name)}
                            @if let Some(stat)=r.agents.get(agent.id()){small{(when(stat.last_at,v.offset))}}
                            @else{small{"No requests in range"}}}
                            strong{(count)}(icon("arrow"))
                        }
                    }
                }
                h2{"By tool"}
                @for (kind,label) in KINDS{
                    @if let Some(stat)=r.tools.get(kind){(breakdown(label,stat,v.offset))}
                }
                @if t.calls==0{small{"No calls in this period."}}
                details class="guide"{summary{"What counts as a request?"}p{"Each authenticated MCP or REST request counts once. Connection checks include setup and tool discovery. They don’t read health data. Partial results mean some sources failed."}}
                small class="fine-print"{"Updated "(when(r.refreshed,v.offset))" · Totals kept for 30 days"}
            }
        }
    }
}
pub fn report_page(s: &Screen, r: &Report) -> String {
    let updates_view = s.view == "/reports/updates";
    shell(
        "Reports",
        Some(s),
        html! {div class="reports"{
            div class="report-head"{
                h1{"Reports"}
                div class="switch" role="group" aria-label="Reports"{
                    a href="/reports" aria-current=[(!updates_view).then_some("page")]{"Usage"}
                    a href="/reports/updates" aria-current=[updates_view.then_some("page")]{"Data updates"}
                }
            }
            @if updates_view{(updates(s,r))}@else{(usage(s,r))}
        }},
    )
}

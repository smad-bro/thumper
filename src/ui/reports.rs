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
                h2{"Google Health"}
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
            (stamp("Agent request",Some(r.total.last_at.max(s.used.values().copied().max().unwrap_or_default())),offset,"None yet"))
            (stamp("Data returned to agents",Some(r.last_read),offset,"Not recorded"))
            small class="fine-print"{(zone(offset))" · Dates reflect Google Health records. Fitbit sync time is unavailable."}
        }
    }}
}

pub(super) fn details(s: &Screen, r: &Report) -> Markup {
    let t = &r.total;
    if t.calls == 0 {
        return html! {};
    }
    let offset = s.v.offset;
    html! {
        div class="access-overview report-details" {
            section{
                h2{"Usage by tool"}
                @for (kind,label) in KINDS {
                    @if let Some(row)=r.tools.get(kind){
                        (breakdown(label,row,offset))
                    }
                }
            }
            section{
                h2{"Activity"}
                (stamp("Last request",Some(t.last_at),offset,"None"))
                (stamp("Last health data shared",Some(r.last_read),offset,"None in this period"))
                div class="stamp"{span{"Average response time"}b{(t.elapsed/t.calls)" ms"}}
                details class="ledger daily"{
                    summary{"Daily totals"}
                    @for (day,row) in r.daily.iter().rev(){
                        div class="stamp"{span{(date(*day).format("%a, %b %-d"))}b{(row.calls)}}
                    }
                }
                small class="fine-print"{"Updated "(when(r.refreshed,offset))" · "(zone(offset))}
            }
        }
    }
}
fn breakdown(label: &str, t: &Totals, offset: i32) -> Markup {
    html! {
        details class="ledger"{
            summary{span{(label)}strong{(t.calls)}}
            (stamp("Last request",Some(t.last_at),offset,"None"))
            div class="stamp"{span{"MCP / REST"} b{(t.mcp)" / "(t.calls-t.mcp)}}
        }
    }
}
pub fn readings_page(s: &Screen, r: &Report) -> String {
    shell(
        "Latest readings",
        Some(s),
        html! {
            div class="reports"{
                a class="back" href="/"{(icon("back"))"Overview"}
                h1{"Latest readings"}
                (updates(s,r))
            }
        },
    )
}

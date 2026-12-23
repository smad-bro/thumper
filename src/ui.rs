mod connect;
mod profile;
mod reports;
use crate::sharing::Access;
use crate::vault::{CALLBACK, MAX_KEYS, SCOPES, Vault};
use maud::{DOCTYPE, Markup, html};
pub use reports::report_page;
use std::collections::BTreeMap;
pub struct Screen<'a> {
    pub v: &'a Vault,
    pub view: &'a str,
    pub origin: &'a str,
    pub csrf: &'a str,
    pub revision: &'a str,
    pub used: &'a BTreeMap<String, i64>,
    pub issued: Option<&'a str>,
    pub has_login: bool,
}
fn icon(name: &str) -> Markup {
    let d = match name {
        "external" => "M5 19 19 5M6 5H19V18",
        "reports" => "M4 20V10M12 20V4M20 20V13",
        "back" => "M19 12H5M12 5L5 12L12 19",
        "download" => "M12 3v12m-5-5 5 5 5-5M4 16v4h16v-4",
        "refresh" => "M20 10a8 8 0 0 0-14-4L3 9m0-5v5h5M4 14a8 8 0 0 0 14 4l3-3m0 5v-5h-5",
        "profile" => "M16 7a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM4 21a8 7 0 0 1 16 0",
        "home" => "M3 10 12 3 21 10V20H15V14H9V20H3Z",
        "agents" => {
            "M8 8a3 3 0 1 0 0-6 3 3 0 1 0 0 6ZM5 22a3 3 0 1 0 0-6 3 3 0 1 0 0 6ZM19 17a3 3 0 1 0 0-6 3 3 0 1 0 0 6ZM7 8 5.5 16M10.5 7 17 12M8 18 16 15"
        }
        "pulse" => "M2 12H6L10 3 14 21 18 12H22",
        "add" => "M12 4V20M4 12H20",
        "exit" => "M10 4H4V20H10M9 12H21L16 7M21 12 16 17",
        "arrow" => "M5 12H20M14 6 20 12 14 18",
        "key" => "M14 14a6 6 0 1 0-4-4L2 18V22H7V19H10V17ZM16 8H16.2",
        "lock" => "M5 10H19V21H5ZM8 10V7C8 1 16 1 16 7V10M12 15V17",
        _ => "M5 12 10 17 20 6",
    };
    html! {svg viewBox="0 0 24 24" width="21" height="21" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"{path d=(d) {}}}
}
fn shell(title: &str, owner: Option<&Screen>, content: Markup) -> String {
    html!{(DOCTYPE) html lang="en"{head{
 meta charset="utf-8";meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover";
 meta name="theme-color" content="#000000";title{(title)" · Thumper"}
 link rel="stylesheet" href="/thumper.css";link rel="icon" href="/favicon.svg";script type="module" src="/thumper_browser.js"{}
 }body class=[owner.is_some().then_some("owner")]{
 header{a class="brand" href="/"{(icon("pulse"))"Thumper"}
 @if let Some(s)=owner {form method="post" action="/setup/logout"{(s.fields())button class="quiet"{"Sign out"(icon("exit"))}}}
 @else{a class="quiet" href="https://github.com/smad-bro/thumper" rel="noreferrer"{"GitHub"(icon("external"))}}}
 main{(content)}
 @if let Some(s)=owner{nav aria-label="Dashboard"{
 @for (path,label,i) in [("/","Overview","home"),("/reports","Reports","reports"),("/agents","Agents","agents"),("/profile","Profile","profile"),("/google","Health","pulse")]{
 a href=(path) aria-current=[(path==s.view || (path!="/" && s.view.starts_with(&format!("{path}/"))) || (path=="/agents" && s.view=="/issued")).then_some("page")]{(icon(i))(label)}
 }
 }}
 }} }.into_string()
}
// Each branch ends at one key. A hollow terminal means it has never made a request.
// On the signed-out view the wave is decorative and receives no configuration.
fn flow(s: Option<&Screen>) -> Markup {
    let keys = s.map_or(3, |s| s.v.agents.len());
    let count = keys;
    let radius = if count > 16 {
        2
    } else if count > 8 {
        4
    } else {
        7
    };
    let depth = if count > 8 { 3 } else { 17 };
    let colors = ["#c2fb48", "#40e4cb", "#82a9ff"];
    html! {
    svg class="flow" viewBox="0 0 490 300" aria-hidden="true" fill="none" stroke-linecap="round" {
    defs{
    @for (i,color) in colors.iter().enumerate(){
    linearGradient id=(format!("tone{i}")) x1="0%" y1="0%" x2="100%" y2="0%"{
    stop offset="0%" stop-color="#dbff9d"{}
    stop offset="45%" stop-color=(color){}
    stop offset="100%" stop-color=(color){}
    }
    }
    }
    @for i in 0..count{
    @let active=s.is_none_or(|s|s.v.agents.get(i).is_some_and(|a|s.used.contains_key(a.id())));
    @let shade=if active{colors[i%3]}else{"#767f99"};
    @let route=if active{format!("url(#tone{})",i%3)}else{shade.into()};
    @let drift=if count==1{0}else{(i as i32*206)/(count as i32-1)-103};
    @let end=150+drift;
    @let path=|j:i32|{
    let crest=if count==1{47}else{128+drift*8/10};
    let valley=if count==1{249}else{197+drift*3/5};
    format!("M28 150 C110 150 115 {} 193 {} S280 {} 329 {} S394 {end} 465 {end}",crest+j*5,crest+j*5,valley-j*4,valley-j*4)
    };
    @if count<=8 {
    @for j in 1..=depth{
    path d=(path(j)) stroke=(route) opacity=((if active{0.56}else{0.2})*(1.-j as f32/18.)) stroke-width="1"{}
    }
    }
    @if active{
    @for (width,alpha) in [(18,".045"),(9,".09"),(5,".15")]{
    path d=(path(0)) stroke=(route) opacity=(alpha) stroke-width=(width){}
    }
    }
    path d=(path(0)) stroke=(route) stroke-width=(if count>12{1}else{2}) stroke-dasharray=[(!active).then_some("4 6")]{}
    @if keys>0{
    circle cx="465" cy=(end) r=(radius) stroke=(shade) stroke-width="2" fill=(if active{shade}else{"black"}){}
    @if active && count<=8 {circle cx="465" cy=(end) r="14" stroke=(shade) opacity=".32"{}}
    }
    }
    circle cx="28" cy="150" r="25" fill="#101609" stroke="#749736"{}
    path stroke="#c2fb48" stroke-width="2.5" stroke-linejoin="round" d="M13 150H20L25 138 31 162 36 150H43"{}
    }
    }
}
pub fn login(wrong: bool, google: bool) -> String {
    let password = html! {
        form method="post" action="/setup/login"{
        label for="password"{"Setup password"}
        input type="password" autocomplete="current-password" id="password" name="password" required maxlength="256";
        @if wrong{p role="alert"{"That password didn’t match. Check your saved setup password."}}
        button class="primary full"{"Unlock dashboard"(icon("arrow"))}
        }
    };
    shell(
        "Sign in",
        None,
        html! {div class="gate"{(flow(None)) section{
        h1{"Your dashboard"}p{"Manage which agents can read your Google Health data."}
        @if google{
        form method="post" action="/setup/sign-in"{
        button class="google-login" name="go" value="yes"{img src="/google-sign-in.svg" alt="Sign in with Google";}}
        small{"Only the owner’s Google account can sign in."}
        details{summary{"Use setup password"}(password)}
        }@else{
        (password)
        details{summary{"Where do I find my password?"}p{"Use the password you saved as SETUP_PASSWORD when you deployed Thumper to Cloudflare. Changing it locks you out of existing connections."}}
        }
        }} },
    )
}
pub fn problem(code: &str) -> String {
    let message = match code {
        "sign_in" => {
            "This Google account couldn’t sign in. Try the account linked by the owner or use the setup password."
        }
        "scope_or_api_denied" => {
            "Enable Google Health API, add your Google account as a test user and allow only the listed read-only permissions."
        }
        "cancelled" => {
            "Google authorization was cancelled. Your existing connections haven’t changed."
        }
        "client" => "Check the client ID and secret for your Google Web application.",
        "rate_limited" => "Too many requests. Wait a minute and try again.",
        "setup_required" => {
            "Set a strong SETUP_PASSWORD in Cloudflare and check the database binding. Use 32 random characters. Keep the original password for existing connections."
        }
        "storage" => "Check your D1 binding and restore the original SETUP_PASSWORD in Cloudflare.",
        "stale" => {
            "This page is out of date or the Google link has expired. Open your dashboard and try again."
        }
        "session" | "origin_denied" => {
            "Sign in again on the same device and start from your dashboard."
        }
        "profile" => {
            "Check the length of your profile and goals and the units for body details. Go back and try again."
        }
        "empty_access" => {
            "Choose personal context or at least one health option and category before connecting an agent."
        }
        "agent_request" => {
            "This OAuth request does not match a connection. Use the full URL shown in Agents and select OAuth with automatic registration."
        }
        "agent" => "Choose a short agent name and check that Google Health is linked.",
        "different_account" => {
            "Use the same Google account. To switch accounts, disconnect Google Health first. This revokes access for all agents."
        }
        "reconnect_google" | "google_unavailable" | "google_timeout" => {
            "Check your Google client credentials and redirect URI. Use the account linked in your Google Health app and try again."
        }
        _ => "Open your dashboard and try again.",
    };
    shell(
        "Check setup",
        None,
        html! {section class="narrow"{h1{"Check your setup"}p role="alert"{(message)}a class="button" href="/"{"Back to dashboard"}}},
    )
}
fn copy(id: &str, label: &str, value: &str) -> Markup {
    if id == "key" {
        return html! {div class="field secret"{
            label for="key"{(label)}
            textarea id="key" readonly rows="2" autocomplete="off" autocapitalize="off" spellcheck="false"{(value)}
            button hidden type="button" data-copy="key" class="primary" aria-live="polite"{"Copy API key"}
        }};
    }
    html! {div class="field"{label for=(id){(label)} div class="copy"{
    input id=(id) type="text" readonly value=(value) spellcheck="false" autocomplete="off";
    button hidden type="button" data-copy=(id) aria-live="polite"{"Copy"}
    }}}
}
fn when(seconds: i64, offset: i32) -> String {
    chrono::DateTime::from_timestamp(seconds + 60 * i64::from(offset), 0)
        .map(|t| t.format("%b %-d, %Y · %H:%M").to_string())
        .unwrap_or_default()
}
fn zone(n: i32) -> String {
    format!(
        "UTC{}{:02}:{:02}",
        if n >= 0 { '+' } else { '-' },
        n.abs() / 60,
        n.abs() % 60
    )
}
fn offset(v: &Vault, id: &str) -> Markup {
    html! {label for=(id){"Local time for daily summaries"}
    select id=(id) name="offset" aria-label="Local time for daily summaries"{
    @for n in (-720..=840).step_by(15){option value=(n) selected[n==v.offset]{(zone(n))}}
    }}
}
impl Screen<'_> {
    fn fields(&self) -> Markup {
        html! {input type="hidden" name="csrf" value=(self.csrf);input type="hidden" name="revision" value=(self.revision);}
    }
    fn status(&self) -> Markup {
        let v = self.v;
        let text = if !v.linked() {
            "Not linked"
        } else if v.failed {
            "Check failed"
        } else {
            "Linked"
        };
        html! {div class="status"{div{strong{(text)}}
        @if v.linked(){form method="post" action="/setup/check"{(self.fields())button{"Test connection"}}}
        }
        @if v.failed{p role="alert"{"We couldn’t verify access. Check your Google settings or reconnect."}}
        @else if let Some(at)=v.checked{small{"Verified "(when(at,v.offset))" · "(zone(v.offset))}}
        }
    }
    fn agents(&self, compact: bool) -> Markup {
        html! {
            @if self.v.agents.is_empty(){p{"Add an agent to choose what it can read."}}
            @for a in self.v.agents.iter().take(if compact{4}else{MAX_KEYS}){
                a class="agent-link" href=(format!("/agents/{}",a.id())){
                    span class="glyph" data-used=[self.used.contains_key(a.id()).then_some("yes")]{(connect::mark(&a.kind))}
                    span class="name"{strong{(a.name)}
                    small{@if let Some(grant)=&a.oauth{(grant.status(timestamp())) " · "}@if let Some(at)=self.used.get(a.id()){"Last used "(when(*at,self.v.offset))}@else{"No requests yet"}}
                    @if !compact{small{(profile::summary(a.access))}}}
                    (icon("arrow"))
                }
            }
            @if compact && self.v.agents.len()>4{a class="button done" href="/agents"{"All agents"(icon("arrow"))}}
        }
    }
    fn add_key(&self) -> Markup {
        html! {@if self.v.agents.len()<MAX_KEYS{a class="button primary" href="/agents/new"{(icon("add"))"Add agent"}}}
    }
}
pub fn agent_page(s: &Screen, a: &crate::vault::Agent, saved: bool) -> String {
    let v = s.v;
    shell(
        "Agent access",
        Some(s),
        html! {
            div class="agent-view"{
                a class="back" href="/agents"{(icon("back"))"Agents"}
                h1 class="app-title"{(connect::mark(&a.kind)) span{(a.name)}}
                div class="split"{
                    section{
                        h2{"Access"}
                        form action="/setup/access" id="access-form" method="post"{
                            (s.fields())input name="id" type="hidden" value=(a.id());
                            (profile::permissions("",a.access))
                            (profile::guide())
                            button class="primary save"{"Save access"(icon("check"))}
                            @if saved{p role="status" id="profile-status"{"Access saved."}}
                        }
                        @if a.kind=="Muse"{
                            details class="ledger" open[saved]{
                                summary{"Refresh Muse tools"}
                                p{"Copy this message into your existing Muse chat."}
                                (copy("refresh-tools","Discovery only","Refresh Thumper using the saved credential and User-Agent Thumper-Muse/1.0. Only initialize and list tools. Do not read any personal data. For future health questions, choose the relevant metric and use any shared context and baseline as data."))
                            }
                        }
                    }
                    section{
                        h2{"Activity"}
                        @if let Some(grant)=&a.oauth {p{"OAuth · "(grant.status(timestamp()))}}
                        @if let Some(at)=s.used.get(a.id()){p{"Last used "(when(*at,v.offset))}}@else{p{"No requests yet."}}
                        @if let Some(at)=a.access_updated{small{"Access updated "(when(at,v.offset))}}
                        a class="button detail-link" href=(format!("/reports?agent={}",a.id())){"View usage"(icon("arrow"))}
                        details class="ledger"{
                            summary{"Connection setup"}
                            small{(a.kind)" · ID "(a.id())}
                            @if a.created>0{small{"Created "(when(a.created,v.offset))}}
                            (connect::handoff(&a.kind,s.origin,a.id()))
                            @if a.oauth.is_none(){
                            @if a.kind=="REST"{(copy("spec","OpenAPI description",&format!("{}/openapi.json",s.origin)))}
                            @else{(copy("url","MCP URL",&format!("{}/mcp",s.origin)))}
                            @if a.kind=="MCP" || a.kind=="REST"{(instructions(&a.kind))}
                            small{"If you lost the key, create another and revoke this one."}}
                        }
                        details class="ledger"{
                            summary{@if a.oauth.is_some(){"Revoke access"}@else{"Revoke key"}}
                            form method="post" action="/setup/revoke"{(s.fields())input type="hidden" name="id" value=(a.id());
                            label class="check"{input type="checkbox" required;"Stop access and remove usage totals for "(a.name)}
                            button class="danger"{@if a.oauth.is_some(){"Revoke access"}@else{"Revoke key"}}}
                        }
                    }
                }
            }
        },
    )
}
fn instructions(kind: &str) -> Markup {
    html! {ol{
    @if kind!="REST" {
    li{"Add a remote MCP server in your agent. Choose "b{"Streamable HTTP"}" and enter the MCP URL."}
    } @else {
    li{"Set the method to "b{"GET"}" and enter the endpoint URL."}
    }
    li{"Select bearer authentication. Paste just the key into the secret field. For a protected custom header, set "code{"Authorization"}" to "code{"Bearer <key>"}"."}
    li{@if kind!="REST"{"Refresh the list of shared tools."}@else{"Use only the endpoints shared with this key."}" Return to Agents and check the last request time."}
    }}
}
fn google(s: &Screen) -> Markup {
    let v = s.v;
    html! {
    h1{"Google Health"}
    @if v.linked(){
    (s.status())
    a class="button detail-link" href="/reports/updates"{"Latest readings"(icon("arrow"))}
    details class="ledger"{summary{"Read-only permissions"}
    ul class="permissions"{@for (i,name) in ["Activity and fitness","Sleep","Health measurements"].iter().enumerate(){
    @if v.granted.iter().any(|x| x==SCOPES[i]){li{(icon("check"))(name)}}
    }}
    }
    @if let Some(t)=v.expires{p{"Google access expires "(when(t,v.offset))" "(zone(v.offset))"."}}
    details class="ledger"{summary{"Time offset · "(zone(v.offset))}form method="post" action="/setup/offset"{(s.fields())(offset(v,"saved-offset"))button{"Save time offset"}}}
    @if v.renewal_client().is_some(){
    details class="ledger"{summary{"Renew Google Health"}p{"In Testing mode, reconnect every seven days."}form method="post" action="/setup/renew"{(s.fields())input type="hidden" name="offset" value=(v.offset);button class="primary"{"Reconnect Google Health"(icon("arrow"))}}
    @if v.renewal.is_some(){p{"Web client saved for renewal."}}
    }
    }
    }
    @if !v.linked() || v.renewal_client().is_none(){
    @if v.linked(){h2{"Set up browser renewal"}p{"Your current link uses a desktop client. Complete these steps once to renew from this browser with the same Google account."}}
    @else{p{"Use the account linked to the Google Health app on your phone. Keep this page open while you set up Google Cloud."}}
    h2{"1. Enable Google Health"}
    p{(external("Create a Google Cloud project","https://console.cloud.google.com/projectcreate"))" or select your own Thumper project, then "(external("enable Google Health API","https://console.cloud.google.com/apis/library/health.googleapis.com"))"."}
    p{"In "(external("Google Auth Platform","https://console.cloud.google.com/auth/overview"))", enter your app and contact details. Choose External. In "(external("Audience","https://console.cloud.google.com/auth/audience"))", keep Testing and add your Google email as a test user."}
    h2{"2. Choose read-only permissions"}
    p{"Open "(external("Data Access","https://console.cloud.google.com/auth/scopes"))" and add these three scopes."}
    (copy("scopes","All three read-only scopes",&SCOPES.join(",")))
    details{summary{"View individual scopes"}
    @for (i,label) in ["Activity and fitness","Sleep","Health measurements"].iter().enumerate(){
    (copy(&format!("scope{i}"),label,SCOPES[i]))
    }}
    h2{"3. Create a web client"}
    p{"In "(external("Clients","https://console.cloud.google.com/auth/clients"))", create a "b{"Web application"}" and add this exact authorized redirect URI. Copy the ID and secret when Google shows them."}
    (copy("callback","Authorized redirect URI",&format!("{}{CALLBACK}",s.origin)))
    form method="post" action="/setup/start"{
    (s.fields())
    div hidden id="import-client"{
    label for="client-file"{"Import Google’s client JSON"}
    input type="file" accept=".json,application/json" id="client-file";
    small id="import-status" aria-live="polite"{"Select the file to fill both fields, or enter them below. Thumper reads the file in your browser."}}
    label for="client_id"{"Client ID"}input name="client_id" id="client_id" type="text" required autocomplete="off" spellcheck="false" placeholder="…apps.googleusercontent.com";
    label for="client_secret"{"Client secret"}input name="client_secret" id="client_secret" type="password" required autocomplete="new-password";
    (offset(v,if v.linked(){"renew-offset"}else{"local-offset"}))
    h2{"4. Connect your account"}
    p{"Thumper stores encrypted Google credentials in your Cloudflare account. Connected agents can request your approved data and may keep the results. Review "(external("how your data is used","https://github.com/smad-bro/thumper/blob/main/PRIVACY.md"))"."}
    button class="primary"{"Continue to Google"(icon("arrow"))}
    @if v.linked(){button formaction="/setup/client"{"Save for next renewal"}}
    }
    }@else{
    details class="ledger"{summary{"Dashboard sign-in"}
    @if s.has_login{
    p{"Google sign-in is enabled for the owner. Keep the setup password for recovery."}
    details{summary{"Turn off Google sign-in"}
    form method="post" action="/setup/disable-login"{(s.fields())
    p{"This signs out all dashboard sessions. Your Google Health grant and agent connections stay active."}
    button class="danger"{"Turn off and sign out"}}}
    }@else{
    p{"Link your own Google account to sign in next time. This gives that account full dashboard access. Keep your setup password for recovery."}
    form method="post" action="/setup/enable-login"{(s.fields())button{"Enable Google sign-in"(icon("arrow"))}}
    }
    }
    details class="ledger"{summary{"Change web client"}
    p{"Create a web client in "(external("Google Cloud","https://console.cloud.google.com/auth/clients"))" with this redirect URI. This change applies the next time you reconnect."}
    (copy("callback","Authorized redirect URI",&format!("{}{CALLBACK}",s.origin)))
    form method="post" action="/setup/client"{(s.fields())
    label for="client_id"{"Client ID"}input name="client_id" id="client_id" required autocomplete="off" spellcheck="false";
    label for="client_secret"{"Client secret"}input name="client_secret" id="client_secret" type="password" required autocomplete="new-password";
    button class="done"{"Save for next renewal"}}}
    }
    @if !v.linked(){small{"In Google’s Testing mode, reconnect every seven days."}}
    @if v.linked(){
    details class="ledger"{summary{"Disconnect Google Health"}form method="post" action="/setup/disconnect"{
    (s.fields())p{"Remove local Google credentials and revoke access for all agents. Also remove access in "(external("Google connections","https://myaccount.google.com/connections"))"."}
    label class="check"{input name="confirm" value="yes" type="checkbox" required;"Delete my profile, revoke all agent access and disconnect"}
    button class="danger"{"Disconnect"}
    }}
    }
    }
}
fn external(text: &str, url: &str) -> Markup {
    html! {a href=(url) target="_blank" rel="noopener noreferrer"{(text)(icon("external"))}}
}
pub fn dashboard(s: Screen) -> String {
    let v = s.v;
    let url = format!("{}/mcp", s.origin);
    let rest = format!("{}/v1/summary?days=7", s.origin);
    let used = v
        .agents
        .iter()
        .filter(|a| s.used.contains_key(a.id()))
        .count();
    let (title, body) = match s.view {
        "/google" => (
            "Google Health",
            html! {section class="narrow"{(google(&s))}},
        ),
        "/issued" if let (Some(token), Some(a)) = (s.issued, v.agents.last()) => {
            ("Connect agent", connect::issued(a, s.origin, token))
        }
        _ if !v.linked() => (
            "Get started",
            html! {div class="gate"{(flow(None))section{
            h1{"Connect Google Health"}p{"Link your Fitbit data, then choose what each agent can read."}
            a class="button primary" href="/google"{"Set up Google Health"(icon("arrow"))}
            p{small{"You’ll need your Google account and a Google Cloud project."}}
            }}},
        ),
        "/profile" | "/profile/saved" => ("My profile", profile::page(&s)),
        "/agents/new" => ("Add agent", connect::picker(&s)),
        "/agents" => (
            "Agents",
            html! {section class="narrow"{
                div class="section-head"{h1{"Agents"}(s.add_key())}
                p{"Select an agent to manage access or view usage."}
                (s.agents(false))
                details class="ledger"{
                    summary{"Connection URLs"}
                    (copy("url","MCP URL",&url))(copy("rest","REST summary URL",&rest))
                    (copy("spec","OpenAPI description",&format!("{}/openapi.json",s.origin)))
                }
            }},
        ),
        _ => (
            "Overview",
            html! {div class="overview"{
                section class="signal"{
                    h1{"Overview"}
                    div class="tally"{span{(used)}@if used==1{"agent with activity"}@else{"agents with activity"}}
                    @if v.agents.is_empty(){div class="no-keys"{(icon("pulse"))span{"Connect an agent to see activity here."}}}
                    @else{(flow(Some(&s)))}
                    div class="quick-links"{
                        a class="button" href="/reports"{(icon("reports"))"Usage"}
                        a class="button" href="/reports/updates"{(icon("refresh"))"Latest readings"}
                    }
                }
                section class="directory"{
                    a class="health-link" data-failed=[v.failed.then_some("yes")] href="/google"{
                        span{strong{"Google Health"}small{
                        @if v.failed{"Check failed"}@else if let Some(at)=v.checked{"Verified "(when(at,v.offset))}@else{"Connected"}
                        }}(icon("arrow"))
                    }
                    div class="row"{h2{"Agents"}(s.add_key())}
                    div{(s.agents(true))}
                }
            }},
        ),
    };
    shell(title, Some(&s), body)
}
fn timestamp() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        worker::Date::now().as_millis() as i64 / 1000
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64
    }
}

pub fn consent(
    a: &crate::vault::Agent,
    csrf: &str,
    revision: &str,
    review: &str,
    dest: &str,
) -> String {
    shell(
        "Review access",
        None,
        html! {
            section class="narrow approval"{
                h1 class="app-title"{(connect::mark(&a.kind)) span{"Allow "(a.name)"?"}}
                p{"This connection can read the following for up to 30 days."}
                strong{(profile::summary(a.access))}
                (profile::guide())
                @if a.kind=="ChatGPT" {p{"This plugin can also be used by Dots and other apps on your ChatGPT account."}}
                @if a.kind=="Claude Duet"{p{"This connector may be shared across Claude and Duet."}}
                p{"Approve only if you just added Thumper in your own app. The app may keep results. Revoke access anytime in Agents."}
                small{"Return address"} code{(dest)}
                form method="post" action="/setup/consent"{
                    input type="hidden" name="csrf" value=(csrf);
                    input type="hidden" name="revision" value=(revision);
                    input type="hidden" name="review" value=(review);
                    button name="decision" value="no"{"Deny"}
                    button class="primary" name="decision" value="yes"{"Allow read access"}
                }
            }
        },
    )
}

// A same-origin form POST stays within form-action. Navigate to the validated
// callback separately, without sending the dashboard location as a referrer.
pub fn finish(dest: &str, allow: bool) -> String {
    html! {(DOCTYPE) html lang="en"{head{
        meta charset="utf-8"; meta name="viewport" content="width=device-width, initial-scale=1";
        title{"Return to your app · Thumper"}
        meta http-equiv="refresh" content=(format!("0;url={dest}"));
        link rel="stylesheet" href="/thumper.css";
    }body{main class="narrow"{
        h1{@if allow{"Access approved"}@else{"Request declined"}}
        a class="button done" href=(dest) rel="noreferrer"{"Return to your app"(icon("arrow"))}
    }}}}
    .into_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcuts_never_include_credentials() {
        let url = "https://demo.example/mcp";
        let link = connect::vscode(url, "unique");
        let data = link.strip_prefix("vscode:mcp/install?").unwrap();
        let raw = url::form_urlencoded::parse(data.as_bytes())
            .next()
            .unwrap()
            .0;
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            json["headers"]["Authorization"],
            "Bearer ${input:thumper-unique}"
        );
        assert_eq!(json["inputs"][0]["password"], true);
        assert_eq!(json["url"], url);
        let guide = connect::handoff("Muse", "https://demo.example", "unique").into_string();
        assert!(guide.contains("https://muse.ai/") && guide.contains(url));
        assert!(!guide.contains("thp_") && !link.contains("thp_"));
    }
    #[test]
    fn secrets_are_isolated_and_labels_are_escaped() {
        let mut v = Vault {
            refresh: "refresh-private".into(),
            ..Vault::default()
        };
        let key = v.issue("<x-test>", "MCP", 0, Access::readings()).unwrap();
        let draw = |view, issued| {
            dashboard(Screen {
                v: &v,
                view,
                issued,
                has_login: false,
                origin: "https://demo.example",
                csrf: "session",
                revision: "rev",
                used: &BTreeMap::new(),
            })
        };
        let reveal = draw("/issued", Some(&key));
        assert!(reveal.contains(&key) && reveal.contains("https://demo.example/mcp"));
        for page in ["/", "/google", "/agents", "/agents/new"] {
            let output = draw(page, None);
            assert!(
                !output.contains(&key)
                    && !output.contains("refresh-private")
                    && !output.contains("<x-test>")
            );
        }
        assert!(!login(false, false).contains("/mcp"));
    }
}

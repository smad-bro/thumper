use crate::health::{Signal, Window, signals};
use crate::oauth;
use crate::protocol::{self, Action};
use crate::reports::Event;
use crate::vault::Vault;
use crate::{baseline, sharing::Access};
mod dashboard;
use chrono::{DateTime, TimeDelta};
use futures::{
    FutureExt, StreamExt,
    future::{Either, select},
    stream,
};
use serde_json::{Value, json};
use std::time::Duration;
use url::form_urlencoded;
use worker::{wasm_bindgen::JsValue, *};

type Outcome<T> = std::result::Result<T, Fault>;
#[derive(Clone, Copy)]
struct Fault(u16, &'static str);
const BAD: Fault = Fault(400, "invalid_request");
const UPSTREAM: Fault = Fault(502, "google_unavailable");
const CONFIG: Fault = Fault(503, "setup_required");
impl From<worker::Error> for Fault {
    fn from(_: worker::Error) -> Self {
        UPSTREAM
    }
}

fn reply(status: u16, v: Value) -> Result<Response> {
    Ok(Response::from_json(&v)?.with_status(status))
}
fn error(f: Fault) -> Result<Response> {
    reply(f.0, json!({"error":f.1}))
}

#[event(scheduled)]
pub async fn clean_reports(_event: ScheduledEvent, env: Env, _ctx: ScheduleContext) {
    if let Ok(db) = env.d1("THUMPER_DB")
        && dashboard::usage::expire(&db).await.is_err()
    {
        console_error!("Report expiration failed");
    }
}

#[event(fetch)]
pub async fn main(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let mut res = match route(&mut req, &env).await {
        Ok(r) => r,
        Err(f) if dashboard::is_page(&req.path()) => {
            Response::from_html(crate::ui::problem(f.1))?.with_status(f.0)
        }
        Err(f) => error(f)?,
    };
    let status = res.status_code();
    let h = res.headers_mut();
    h.set("Cache-Control", "no-store, private")?;
    h.set("X-Content-Type-Options", "nosniff")?;
    h.set(
        "Referrer-Policy",
        if req.path() == "/setup/consent" {
            "no-referrer"
        } else {
            "same-origin"
        },
    )?;
    h.set(
        "Content-Security-Policy",
        "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; style-src 'self'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self'; form-action 'self' https://accounts.google.com",
    )?;
    h.set("X-Robots-Tag", "noindex, nofollow")?;
    if status == 401 && !dashboard::is_page(&req.path()) {
        if oauth::mcp_id(&req.path()).is_some() {
            let origin = req.url()?.origin().ascii_serialization();
            h.set("WWW-Authenticate",&format!(r#"Bearer resource_metadata="{origin}/.well-known/oauth-protected-resource{}", scope="thumper.read offline_access""#,req.path()))?
        } else {
            h.set("WWW-Authenticate", "Bearer realm=\"thumper\"")?
        }
    }
    if status == 429 {
        h.set("Retry-After", "60")?
    }
    if status == 405 {
        h.set(
            "Allow",
            if matches!(
                req.path().as_str(),
                "/mcp" | "/oauth/token" | "/oauth/register"
            ) || oauth::mcp_id(&req.path()).is_some()
                || req.path().starts_with("/setup/")
                || req.path().starts_with("/oauth/register/")
            {
                "POST"
            } else {
                "GET"
            },
        )?
    }
    Ok(res)
}

async fn route(req: &mut Request, env: &Env) -> Outcome<Response> {
    let url = req.url().map_err(|_| BAD)?;
    if url.scheme() != "https" && !matches!(url.host_str(), Some("localhost" | "127.0.0.1")) {
        return Err(BAD);
    }
    // A hosted connector may forward its own Origin. Accept it only on the
    // MCP endpoint, then require a connection created for that provider.
    let requested = req.headers().get("Origin")?;
    let own = url.origin().ascii_serialization();
    let oauth_path = oauth::mcp_id(url.path()).is_some();
    let mcp = url.path() == "/mcp" || oauth_path;
    let provider = match requested.as_deref() {
        None => None,
        Some(origin) if origin == own => None,
        Some(origin) if mcp && req.method() == Method::Post && url.query().is_none() => Some(
            crate::agents::APPS
                .iter()
                .find(|app| {
                    app.site == Some(origin)
                        && (app.group == crate::agents::Group::OAuth) == oauth_path
                })
                .ok_or(Fault(403, "origin_denied"))?,
        ),
        _ => return Err(Fault(403, "origin_denied")),
    };
    let database = env.d1("THUMPER_DB").ok();
    if let Some(db) = &database
        && dashboard::agent_auth::public(url.path())
    {
        return dashboard::agent_auth::client(req, env, db, &url).await;
    }
    if let Some(db) = &database
        && dashboard::is_page(url.path())
    {
        return dashboard::handle(req, env, db, &url).await;
    }
    let auth = req.headers().get("Authorization")?.unwrap_or_default();
    if oauth_path {
        oauth::bearer(&auth).ok_or(Fault(401, "invalid_token"))?;
    } else {
        protocol::bearer(&auth).map_err(|reason| Fault(401, reason))?;
    }
    let denied = Fault(401, "invalid_agent_key");
    let limiter = env.rate_limiter("LIMITER").map_err(|_| CONFIG)?;
    let ip = req.headers().get("CF-Connecting-IP")?.unwrap_or_default();
    if !limiter
        .limit(format!("api:{}", crate::vault::digest(&ip)))
        .await?
        .success
    {
        return Err(Fault(429, "rate_limited"));
    }
    let (mut config, revision) = if let Some(db) = &database {
        dashboard::config(db, &dashboard::password(env)?).await?
    } else {
        (dashboard::legacy(env)?, String::new())
    };
    let agent = if oauth_path {
        oauth::authorize(
            &config,
            &auth,
            url.as_str(),
            Date::now().as_millis() as i64 / 1000,
        )
    } else {
        config.authorize(&auth)
    }
    .ok_or(denied)?;
    if provider.is_some_and(|app| agent.kind != app.name) {
        return Err(Fault(403, "origin_denied"));
    }
    if !limiter.limit("authorized".into()).await?.success {
        return Err(Fault(429, "rate_limited"));
    }
    let start = Date::now().as_millis();
    let mut event = Event::new(url.path());
    let setup = config
        .setups
        .iter()
        .position(|s| s.agent.id() == agent.id());
    if let Some(index) = setup {
        // Discovery only until the owner saves the tested connection.
        let rest = agent.kind == "REST";
        if (rest && (!matches!(url.path(), "/healthz" | "/openapi.json") || url.query().is_some()))
            || (!rest && !mcp)
        {
            return Err(Fault(403, "setup_incomplete"));
        }
        let response = api(req, &url, &config, agent.access, &mut event, true).await?;
        if response.status_code() == 200 && (rest || event.listed) && !config.setups[index].verified
        {
            config.setups[index].verified = true;
            dashboard::save(
                database.as_ref().ok_or(CONFIG)?,
                &dashboard::password(env)?,
                &config,
                &revision,
            )
            .await?;
        }
        return Ok(response);
    }
    let res = api(req, &url, &config, agent.access, &mut event, false).await;
    if let Some(db) = database
        && (mcp || url.path().starts_with("/v1/"))
    {
        event.failed |= !res
            .as_ref()
            .is_ok_and(|response| response.status_code() < 400);
        let sample = dashboard::usage::Sample {
            key_id: agent.id(),
            revision: &revision,
            offset: config.offset,
            mcp,
            elapsed: Date::now().as_millis().saturating_sub(start) as i64,
            event,
        };
        // A reporting outage must not fail an otherwise successful agent request.
        if dashboard::usage::record(&db, sample).await.is_err() {
            console_error!("Usage counter update failed");
        }
    }
    res
}
async fn api(
    req: &mut Request,
    url: &url::Url,
    config: &Vault,
    access: Access,
    event: &mut Event,
    setup: bool,
) -> Outcome<Response> {
    if url.path() == "/mcp" || oauth::mcp_id(url.path()).is_some() {
        if req.method() != Method::Post {
            return Err(Fault(405, "method_not_allowed"));
        }
        if url.query().is_some() {
            return Err(BAD);
        }
        if let Some(version) = req.headers().get("MCP-Protocol-Version")?
            && !matches!(version.as_str(), "2025-03-26" | "2025-06-18" | "2025-11-25")
        {
            return Err(BAD);
        }
        let ct = req.headers().get("Content-Type")?.unwrap_or_default();
        if !ct
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .eq_ignore_ascii_case("application/json")
        {
            return Err(Fault(415, "expected_json"));
        }
        let bytes = bounded_body(req).await?;
        let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
            return Ok(reply(
                400,
                protocol::rpc_error(&Value::Null, -32700, "Parse error"),
            )?);
        };
        event.mcp(&input);
        if setup
            && !matches!(
                input["method"].as_str(),
                Some("initialize" | "notifications/initialized" | "ping" | "tools/list")
            )
        {
            return Err(Fault(403, "setup_incomplete"));
        }
        let message = match protocol::rpc(&input, access) {
            Action::Accepted => return Ok(Response::empty()?.with_status(202)),
            Action::Reply(v) => v,
            Action::Read {
                id,
                operation,
                args,
            } => match read(config, access, operation, args).await {
                Ok(data) => {
                    event.inspect(&data);
                    protocol::tool_result(&id, &data, false)
                }
                Err(Fault(400, _)) => protocol::rpc_error(&id, -32602, "Invalid arguments"),
                Err(f) => protocol::tool_result(&id, &json!({"error":f.1}), true),
            },
        };
        event.listed = input["method"] == "tools/list" && message["result"]["tools"].is_array();
        event.failed = message.get("error").is_some() || message["result"]["isError"] == true;
        return Ok(reply(200, message)?);
    }
    if req.method() != Method::Get {
        return Err(Fault(405, "method_not_allowed"));
    }
    if url.path() == "/healthz" {
        return Ok(reply(
            200,
            json!({"service":"thumper","version":env!("CARGO_PKG_VERSION")}),
        )?);
    }
    if url.path() == "/openapi.json" {
        return Ok(reply(
            200,
            openapi(&url.origin().ascii_serialization(), access),
        )?);
    }
    if let Some(op) = url
        .path()
        .strip_prefix("/v1/")
        .filter(|name| protocol::EXTRAS.iter().any(|(op, _)| op == name))
    {
        if url.query().is_some() {
            return Err(BAD);
        }
        let data = read(config, access, op, json!({})).await?;
        event.inspect(&data);
        return Ok(reply(200, data)?);
    }
    let metric = url
        .path()
        .strip_prefix("/v1/")
        .filter(|s| signals(s).is_some())
        .ok_or(Fault(404, "not_found"))?;
    let mut args = json!({"metric":metric});
    for (key, v) in url.query_pairs() {
        if args.get(key.as_ref()).is_some() {
            return Err(BAD);
        }
        match key.as_ref() {
            "days" => args["days"] = json!(v.parse::<u64>().map_err(|_| BAD)?),
            "until" => args["until"] = json!(v),
            _ => return Err(BAD),
        }
    }
    let data = read(config, access, "health", args).await?;
    event.inspect(&data);
    Ok(reply(200, data)?)
}

async fn bounded_body(req: &mut Request) -> Outcome<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut body = req.stream().map_err(|_| BAD)?;
    while let Some(chunk) = body.next().await {
        let chunk = chunk.map_err(|_| BAD)?;
        if bytes.len() + chunk.len() > 16384 {
            return Err(Fault(413, "body_too_large"));
        }
        bytes.extend(chunk);
    }
    Ok(bytes)
}

fn openapi(origin: &str, access: Access) -> Value {
    let mut paths = json!({});
    let mut operations = access
        .metrics()
        .into_iter()
        .map(|m| (m, format!("Read permitted wearable {m} observations"), true))
        .collect::<Vec<_>>();
    for (op, desc) in protocol::EXTRAS {
        if access.permits(op) {
            operations.push((op, desc.to_string(), false))
        }
    }
    for (m, description, daily) in operations {
        let params = if daily {
            json!([
                {"name":"days","in":"query","schema":{"type":"integer","minimum":1,"maximum":if m=="today"{1}else{30}}},
                {"name":"until","in":"query","description":"Inclusive end date","schema":{"type":"string","format":"date"}}
            ])
        } else {
            json!([])
        };
        paths[format!("/v1/{m}")] = json!({"get":{
        "operationId":format!("get_{}",m.replace('-',"_")),
        "summary":description,"parameters":params,
        "responses":{"200":{"description":"Read-only results within this key's permissions","content":{"application/json":{"schema":{"type":"object","additionalProperties":true}}}},"401":{"description":"Invalid agent token"},"403":{"description":"Not shared"},"429":{"description":"Rate limited"}}
        }});
    }
    json!({"openapi":"3.1.0","info":{"title":"Thumper","version":env!("CARGO_PKG_VERSION")},"servers":[{"url":origin}],"paths":paths,
 "components":{"securitySchemes":{"agent":{"type":"http","scheme":"bearer"}}},"security":[{"agent":[]}]})
}

const NOT_SHARED: Fault = Fault(403, "not_shared");

async fn read(config: &Vault, access: Access, operation: &str, args: Value) -> Outcome<Value> {
    let obj = args.as_object().ok_or(BAD)?;
    let daily = operation == "health";
    if daily
        && obj
            .keys()
            .any(|k| !matches!(k.as_str(), "metric" | "days" | "until"))
        || (!daily && !obj.is_empty())
    {
        return Err(BAD);
    }
    let metric = if daily {
        args["metric"]
            .as_str()
            .filter(|m| signals(m).is_some())
            .ok_or(BAD)?
    } else {
        operation
    };
    if !access.permits(metric) {
        return Err(NOT_SHARED);
    }
    let mut result = json!({});
    if access.profile() {
        result["context"] = config.profile.project(access, config.offset);
    }
    if operation == "profile" {
        return Ok(result);
    }
    let selected = if daily {
        signals(metric).ok_or(BAD)?
    } else {
        &baseline::SIGNALS
    };
    let days = args
        .get("days")
        .map(|x| x.as_u64().ok_or(BAD))
        .transpose()?;
    let until = args
        .get("until")
        .map(|x| x.as_str().ok_or(BAD))
        .transpose()?;
    let now = DateTime::from_timestamp_millis(Date::now().as_millis() as i64).ok_or(CONFIG)?;
    let today = (now + TimeDelta::minutes(i64::from(config.offset))).date_naive();
    let w = Window::parse(today, metric, days, until).ok_or(BAD)?;
    let range = baseline::period(today, w.end.pred_opt().ok_or(BAD)?).ok_or(BAD)?;
    let changes = operation == "insights";
    let token = access_token(config).await?;
    // Filter before building any Google requests, including multi-signal tools.
    // Extend only relevant requests. Never return baseline history as daily rows.
    let results = stream::iter(selected.iter().copied().filter(|s| access.allowed(*s)))
        .map(|s| {
            let token = &token;
            async move {
                let compare = access.comparisons() && baseline::SIGNALS.contains(&s);
                let query = if !daily {
                    Window {
                        start: range.start,
                        end: if changes {
                            range.end.succ_opt().ok_or(BAD)?
                        } else {
                            range.end
                        },
                    }
                } else if compare {
                    Window {
                        start: w.start.min(range.start),
                        end: w.end,
                    }
                } else {
                    w
                };
                Ok::<_, Fault>((s, compare, fetch_metric(s, query, token).await))
            }
        })
        .buffer_unordered(4)
        .collect::<Vec<_>>()
        .await;
    let mut data = json!({});
    let mut summaries = json!({});
    let mut errors = json!({});
    let mut worst = None;
    for item in results {
        let (signal, compare, out) = item?;
        let key = signal.name();
        match out {
            Ok(mut rows) => {
                if compare {
                    if let Some(summary) =
                        baseline::summarize(signal, &rows, range, config.offset, changes)
                    {
                        summaries[key] = summary;
                    }
                    if daily {
                        rows.retain(|row| {
                            baseline::local_day(row, config.offset)
                                .is_some_and(|d| d >= w.start && d < w.end)
                        })
                    }
                }
                if daily {
                    data[key] = Value::Array(rows)
                }
            }
            Err(f) => {
                errors[key] = json!(f.1);
                worst = Some(f)
            }
        }
    }
    if data == json!({}) && summaries == json!({}) {
        return Err(worst.unwrap_or(UPSTREAM));
    }
    result["source"] = json!("google-wearables");
    result["queried_at"] = json!(now.to_rfc3339());
    result["errors"] = errors;
    if daily {
        result["from"] = json!(w.start.to_string());
        result["until"] = json!(w.end.pred_opt().ok_or(BAD)?.to_string());
        result["data"] = data;
    }
    if summaries != json!({}) {
        result[if changes { "insights" } else { "baseline" }] =
            baseline::report(range, summaries, changes);
    }
    Ok(result)
}
// No device history is persisted. One token exchange per read,
// shared across all signal queries for that request.
async fn access_token(config: &Vault) -> Outcome<String> {
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &config.client.id)
        .append_pair("client_secret", &config.client.secret)
        .append_pair("refresh_token", &config.refresh)
        .append_pair("grant_type", "refresh_token")
        .finish();
    let result = exchange(&form).await?;
    result["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .ok_or(UPSTREAM)
}

async fn exchange(form: &str) -> Outcome<Value> {
    let mut init = RequestInit::new();
    init.headers
        .set("Content-Type", "application/x-www-form-urlencoded")?;
    init.with_method(Method::Post)
        .with_body(Some(JsValue::from_str(form)));
    send("https://oauth2.googleapis.com/token", init, true).await
}
async fn fetch_metric(s: Signal, w: Window, token: &str) -> Outcome<Vec<Value>> {
    let mut rows = Vec::new();
    for range in w.chunks(s) {
        let mut page: Option<String> = None;
        for _ in 0..6 {
            let (url, body) = s.request(range, page.as_deref()).map_err(|_| CONFIG)?;
            let mut init = RequestInit::new();
            init.headers
                .set("Authorization", &format!("Bearer {token}"))?;
            if let Some(value) = body {
                init.headers.set("Content-Type", "application/json")?;
                init.with_method(Method::Post)
                    .with_body(Some(JsValue::from_str(&value.to_string())));
            }
            let data = send(url.as_str(), init, false).await?;
            if !data.is_object() {
                return Err(UPSTREAM);
            }
            if let Some(points) = data.get(s.collection()) {
                for p in points.as_array().ok_or(UPSTREAM)? {
                    rows.push(
                        s.project(p)
                            .ok_or(Fault(502, "unexpected_google_response"))?,
                    );
                }
            }
            page = data["nextPageToken"]
                .as_str()
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            if page.is_none() {
                break;
            }
        }
        if page.is_some() {
            return Err(Fault(422, "narrow_date_range"));
        }
    }
    rows.sort_by(|a, b| {
        a.get("date")
            .or_else(|| a.get("start"))
            .and_then(Value::as_str)
            .cmp(
                &b.get("date")
                    .or_else(|| b.get("start"))
                    .and_then(Value::as_str),
            )
    });
    Ok(rows)
}

async fn send(url: &str, mut init: RequestInit, oauth: bool) -> Outcome<Value> {
    init.with_redirect(RequestRedirect::Manual);
    init.headers.set("Accept", "application/json")?;
    let request = Request::new_with_init(url, &init)?;
    let fetch = async {
        let mut res = Fetch::Request(request).send().await?;
        match res.status_code() {
            200..=299 => {}
            400 | 401 if oauth => return Err(Fault(503, "reconnect_google")),
            401 => return Err(Fault(503, "reconnect_google")),
            403 => return Err(Fault(403, "scope_or_api_denied")),
            429 => return Err(Fault(429, "google_rate_limited")),
            400 => return Err(Fault(502, "google_rejected_query")),
            _ => return Err(UPSTREAM),
        }
        let mut buf = Vec::new();
        let mut stream = res.stream()?;
        while let Some(chunk) = stream.next().await {
            let bytes = chunk?;
            if buf.len() + bytes.len() > 4 * 1024 * 1024 {
                return Err(Fault(422, "narrow_date_range"));
            }
            buf.extend(bytes);
        }
        serde_json::from_slice(&buf).map_err(|_| UPSTREAM)
    }
    .boxed_local();
    match select(fetch, Delay::from(Duration::from_secs(12)).boxed_local()).await {
        Either::Left((result, _)) => result,
        Either::Right(_) => Err(Fault(504, "google_timeout")),
    }
}

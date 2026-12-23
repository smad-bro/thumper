use crate::health::{METRICS, Signal, Window, signals};
use crate::protocol::{self, Action, authorized};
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

#[event(fetch)]
pub async fn main(mut req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let mut res = match route(&mut req, &env).await {
        Ok(r) => r,
        Err(f) => error(f)?,
    };
    let status = res.status_code();
    let h = res.headers_mut();
    h.set("Cache-Control", "no-store, private")?;
    h.set("X-Content-Type-Options", "nosniff")?;
    h.set("Referrer-Policy", "no-referrer")?;
    h.set(
        "Content-Security-Policy",
        "default-src 'none'; frame-ancestors 'none'",
    )?;
    if status == 401 {
        h.set("WWW-Authenticate", "Bearer realm=\"thumper\"")?
    }
    if status == 429 {
        h.set("Retry-After", "60")?
    }
    if status == 405 {
        h.set("Allow", if req.path() == "/mcp" { "POST" } else { "GET" })?
    }
    Ok(res)
}

async fn route(req: &mut Request, env: &Env) -> Outcome<Response> {
    let url = req.url().map_err(|_| BAD)?;
    if url.scheme() != "https" && !matches!(url.host_str(), Some("localhost" | "127.0.0.1")) {
        return Err(BAD);
    }
    if let Some(origin) = req.headers().get("Origin")?
        && origin != url.origin().ascii_serialization()
    {
        return Err(Fault(403, "origin_denied"));
    }
    let auth = req.headers().get("Authorization")?.unwrap_or_default();
    let keys = env.secret("AGENT_DIGESTS").map_err(|_| CONFIG)?.to_string();
    if !authorized(&auth, &keys) {
        return Err(Fault(401, "unauthorized"));
    }
    let limiter = env.rate_limiter("LIMITER").map_err(|_| CONFIG)?;
    if !limiter.limit("authorized".into()).await?.success {
        return Err(Fault(429, "rate_limited"));
    }
    if url.path() == "/mcp" {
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
        let mut bytes = Vec::new();
        let mut body = req.stream().map_err(|_| BAD)?;
        while let Some(chunk) = body.next().await {
            let chunk = chunk.map_err(|_| BAD)?;
            if bytes.len() + chunk.len() > 16384 {
                return Err(Fault(413, "body_too_large"));
            }
            bytes.extend(chunk)
        }
        let Ok(input) = serde_json::from_slice::<Value>(&bytes) else {
            return Ok(reply(
                400,
                protocol::rpc_error(&Value::Null, -32700, "Parse error"),
            )?);
        };
        let message = match protocol::rpc(&input) {
            Action::Accepted => return Ok(Response::empty()?.with_status(202)),
            Action::Reply(v) => v,
            Action::Read { id, args } => match read(env, args).await {
                Ok(data) => protocol::tool_result(&id, &data, false),
                Err(Fault(400, _)) => protocol::rpc_error(&id, -32602, "Invalid arguments"),
                Err(f) => protocol::tool_result(&id, &json!({"error":f.1}), true),
            },
        };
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
        return Ok(reply(200, openapi(&url.origin().ascii_serialization()))?);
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
    Ok(reply(200, read(env, args).await?)?)
}

fn openapi(origin: &str) -> Value {
    let mut paths = json!({});
    for &m in METRICS {
        paths[format!("/v1/{m}")] = json!({"get":{
        "operationId":format!("get_{}",m.replace('-',"_")),
        "summary":format!("Read wearable {m} observations"),
        "parameters":[{"name":"days","in":"query","schema":{"type":"integer","minimum":1,"maximum":if m=="today"{1}else{30}}},
        {"name":"until","in":"query","description":"Inclusive end date","schema":{"type":"string","format":"date"}}],
        "responses":{"200":{"description":"Read-only measurements and per-signal availability","content":{"application/json":{"schema":{"type":"object","additionalProperties":true}}}},"401":{"description":"Invalid agent token"},"429":{"description":"Rate limited"}}
        }});
    }
    json!({"openapi":"3.1.0","info":{"title":"Thumper","version":env!("CARGO_PKG_VERSION")},"servers":[{"url":origin}],"paths":paths,
 "components":{"securitySchemes":{"agent":{"type":"http","scheme":"bearer"}}},"security":[{"agent":[]}]})
}

async fn read(env: &Env, args: Value) -> Outcome<Value> {
    let obj = args.as_object().ok_or(BAD)?;
    if obj
        .keys()
        .any(|k| !matches!(k.as_str(), "metric" | "days" | "until"))
    {
        return Err(BAD);
    }
    let metric = args["metric"].as_str().ok_or(BAD)?;
    let selected = signals(metric).ok_or(BAD)?;
    let days = args
        .get("days")
        .map(|x| x.as_u64().ok_or(BAD))
        .transpose()?;
    let until = args
        .get("until")
        .map(|x| x.as_str().ok_or(BAD))
        .transpose()?;
    let offset = env
        .var("UTC_OFFSET_MINUTES")
        .map_err(|_| CONFIG)?
        .to_string()
        .parse::<i64>()
        .ok()
        .filter(|x| (-720..=840).contains(x))
        .ok_or(CONFIG)?;
    let now = DateTime::from_timestamp_millis(Date::now().as_millis() as i64).ok_or(CONFIG)?;
    let today = (now + TimeDelta::minutes(offset)).date_naive();
    let w = Window::parse(today, metric, days, until).ok_or(BAD)?;
    let access = access_token(env).await?;
    let results = stream::iter(selected.iter().copied())
        .map(|s| {
            let token = &access;
            async move { (s.name(), fetch_metric(s, w, token).await) }
        })
        .buffer_unordered(4)
        .collect::<Vec<_>>()
        .await;
    let mut data = json!({});
    let mut errors = json!({});
    let mut worst = None;
    for (key, out) in results {
        match out {
            Ok(rows) => data[key] = Value::Array(rows),
            Err(f) => {
                errors[key] = json!(f.1);
                worst = Some(f)
            }
        }
    }
    if data == json!({}) {
        return Err(worst.unwrap_or(UPSTREAM));
    }
    Ok(
        json!({"source":"google-wearables","from":w.start.to_string(),"until":w.end.pred_opt().ok_or(BAD)?.to_string(),"queried_at":now.to_rfc3339(),"data":data,"errors":errors}),
    )
}

// No device history or account state is persisted. One token exchange per read,
// shared across all signal queries for that request.
async fn access_token(env: &Env) -> Outcome<String> {
    let get = |name: &str| env.secret(name).map(|s| s.to_string()).map_err(|_| CONFIG);
    let form = form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", &get("GOOGLE_CLIENT_ID")?)
        .append_pair("client_secret", &get("GOOGLE_CLIENT_SECRET")?)
        .append_pair("refresh_token", &get("GOOGLE_REFRESH_TOKEN")?)
        .append_pair("grant_type", "refresh_token")
        .finish();
    let mut init = RequestInit::new();
    init.headers
        .set("Content-Type", "application/x-www-form-urlencoded")?;
    init.with_method(Method::Post)
        .with_body(Some(JsValue::from_str(&form)));
    let result = send("https://oauth2.googleapis.com/token", init, true).await?;
    result["access_token"]
        .as_str()
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .ok_or(UPSTREAM)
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

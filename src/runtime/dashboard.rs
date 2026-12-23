//! The browser session cannot authorize REST or MCP. Agent keys cannot open the dashboard.
use super::*;
use crate::sharing::Profile;
use crate::{
    ui,
    vault::{
        self, Agent, CALLBACK, Client, Pending, SCOPES, Session, digest, open, random, same, seal,
    },
};
use std::collections::BTreeMap;
type Fields = BTreeMap<String, String>;
const STALE: Fault = Fault(409, "stale");
const STORE: Fault = Fault(503, "storage");
const DENIED: Fault = Fault(403, "session");
const COOKIE: &str = "__Host-thumper";
fn now() -> i64 {
    Date::now().as_millis() as i64 / 1000
}
fn js(s: &str) -> JsValue {
    JsValue::from_str(s)
}
pub fn password(env: &Env) -> Outcome<String> {
    env.secret("SETUP_PASSWORD")
        .ok()
        .map(|s| s.to_string())
        .filter(|s| vault::strong(s))
        .ok_or(CONFIG)
}
pub fn legacy(env: &Env) -> Outcome<Vault> {
    let get = |n: &str| env.secret(n).map(|s| s.to_string()).map_err(|_| CONFIG);
    let agents = get("AGENT_DIGESTS")?
        .split(',')
        .take(32)
        .enumerate()
        .map(|(i, d)| Agent {
            oauth: None,
            access: Access::readings(),
            name: format!("Imported key {}", i + 1),
            kind: "MCP".into(),
            digest: d.trim().into(),
            created: 0,
            access_updated: None,
        })
        .collect();
    Ok(Vault {
        agents,
        client: Client {
            id: get("GOOGLE_CLIENT_ID")?,
            secret: get("GOOGLE_CLIENT_SECRET")?,
        },
        refresh: get("GOOGLE_REFRESH_TOKEN")?,
        offset: env
            .var("UTC_OFFSET_MINUTES")
            .ok()
            .and_then(|s| s.to_string().parse().ok())
            .filter(|n| (-720..=840).contains(n))
            .ok_or(CONFIG)?,
        granted: SCOPES.map(String::from).into(),
        ..Vault::default()
    })
}
pub fn is_page(path: &str) -> bool {
    matches!(
        path,
        "/" | "/agents"
            | "/agents/new"
            | "/oauth/authorize"
            | "/profile"
            | "/reports"
            | "/reports/updates"
            | "/reports.csv"
            | "/google"
            | "/thumper.css"
            | "/favicon.svg"
            | "/google-sign-in.svg"
            | "/thumper_browser.js"
            | "/thumper_browser_bg.wasm"
            | CALLBACK
    ) || crate::agents::artwork(path).is_some()
        || path.starts_with("/setup/")
        || path.starts_with("/agents/")
}
fn asset(mime: &str, body: &[u8]) -> Outcome<Response> {
    let mut res = Response::from_bytes(body.to_vec())?;
    res.headers_mut().set("Content-Type", mime)?;
    Ok(res)
}
fn page(body: String) -> Outcome<Response> {
    Ok(Response::from_html(body)?)
}
fn redirect(to: &str) -> Outcome<Response> {
    let mut r = Response::empty()?.with_status(303);
    r.headers_mut().set("Location", to)?;
    Ok(r)
}
fn cookie(value: &str, ttl: i64) -> Outcome<Response> {
    let mut res = redirect("/")?;
    res.headers_mut().set(
        "Set-Cookie",
        &format!("{COOKIE}={value}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={ttl}"),
    )?;
    Ok(res)
}
async fn get(db: &D1Database, id: &str) -> Outcome<Option<String>> {
    db.prepare("SELECT value FROM settings WHERE id=?")
        .bind(&[js(id)])?
        .first(Some("value"))
        .await
        .map_err(|_| STORE)
}
async fn change(db: &D1Database, sql: &str, params: &[JsValue]) -> Outcome<usize> {
    db.prepare(sql)
        .bind(params)?
        .run()
        .await
        .map_err(|_| STORE)?
        .meta()?
        .and_then(|m| m.changes)
        .ok_or(STORE)
}
async fn init(db: &D1Database, env: &Env, key: &str) -> Outcome<()> {
    db.exec("CREATE TABLE IF NOT EXISTS settings (id TEXT PRIMARY KEY,value TEXT NOT NULL)")
        .await
        .map_err(|_| STORE)?;
    if get(db, "vault").await?.is_none() {
        let mut v = Vault::default();
        // One-time migration of a v0.1 deployment. Never fall back to old grants after unpairing.
        if env.secret("AGENT_DIGESTS").is_ok() {
            v = legacy(env)?;
            if let Ok(id) = verify(&v).await {
                v.owner = id;
                v.checked = Some(now());
            } else {
                v.failed = true;
            }
        }
        let sealed = seal(key, "vault", &v).ok_or(STORE)?;
        change(
            db,
            "INSERT OR IGNORE INTO settings VALUES ('vault',?)",
            &[js(&sealed)],
        )
        .await?;
    }
    Ok(())
}
pub async fn config(db: &D1Database, key: &str) -> Outcome<(Vault, String)> {
    let raw = get(db, "vault").await?.ok_or(CONFIG)?;
    let mut vault: Vault = open(key, "vault", &raw).ok_or(STORE)?;
    vault.expire_setups(now());
    Ok((vault, raw))
}
pub(super) async fn save(db: &D1Database, key: &str, v: &Vault, prior: &str) -> Outcome<()> {
    let sealed = seal(key, "vault", v).ok_or(STORE)?;
    if change(
        db,
        "UPDATE settings SET value=? WHERE id='vault' AND value=?",
        &[js(&sealed), js(prior)],
    )
    .await?
        != 1
    {
        return Err(STALE);
    }
    Ok(())
}
pub(super) mod agent_auth;
pub(super) mod usage;
#[derive(serde::Deserialize)]
struct Row {
    id: String,
    value: String,
}
async fn uses(db: &D1Database) -> Outcome<BTreeMap<String, i64>> {
    let rows = db
        .prepare("SELECT id,value FROM settings WHERE id LIKE 'use:%'")
        .all()
        .await?
        .results::<Row>()?;
    Ok(rows
        .into_iter()
        .filter_map(|r| Some((r.id.strip_prefix("use:")?.into(), r.value.parse().ok()?)))
        .collect())
}
async fn form(req: &mut Request, origin: &str) -> Outcome<Fields> {
    if req.headers().get("Origin")?.as_deref() != Some(origin) {
        return Err(DENIED);
    }
    let ct = req.headers().get("Content-Type")?.unwrap_or_default();
    if ct.split(';').next() != Some("application/x-www-form-urlencoded") {
        return Err(BAD);
    }
    let mut fields = Fields::new();
    for (k, v) in form_urlencoded::parse(&bounded_body(req).await?) {
        if fields.insert(k.into_owned(), v.into_owned()).is_some() {
            return Err(BAD);
        }
    }
    Ok(fields)
}
async fn identity(token: &str) -> Outcome<String> {
    let init = RequestInit::new();
    init.headers
        .set("Authorization", &format!("Bearer {token}"))?;
    let who = send(
        "https://health.googleapis.com/v4/users/me/identity",
        init,
        false,
    )
    .await?;
    who["healthUserId"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(digest)
        .ok_or(UPSTREAM)
}
async fn verify(v: &Vault) -> Outcome<String> {
    identity(&access_token(v).await?).await
}
async fn callback(
    url: &url::Url,
    db: &D1Database,
    key: &str,
    session: &Session,
    mut v: Vault,
    prior: &str,
) -> Outcome<Response> {
    let raw = get(db, "pending").await?.ok_or(STALE)?;
    let p = open::<Pending>(key, "oauth", &raw).ok_or(STALE)?;
    let params: Fields = url.query_pairs().into_owned().collect();
    let state = params.get("state").ok_or(STALE)?;
    if !p.valid(session, state, &digest(prior), now()) {
        return Err(STALE);
    }
    if change(
        db,
        "DELETE FROM settings WHERE id='pending' AND value=?",
        &[js(&raw)],
    )
    .await?
        != 1
    {
        return Err(STALE);
    }
    let code = params.get("code").ok_or(Fault(400, "cancelled"))?;
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("code", code.as_str()),
            ("client_id", &p.client.id),
            ("client_secret", &p.client.secret),
            (
                "redirect_uri",
                &format!("{}{CALLBACK}", url.origin().ascii_serialization()),
            ),
            ("grant_type", "authorization_code"),
            ("code_verifier", &p.verifier),
        ])
        .finish();
    let data = exchange(&body).await?;
    let scopes = data["scope"]
        .as_str()
        .and_then(vault::granted)
        .ok_or(Fault(403, "scope_or_api_denied"))?;
    let refresh = data["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(Fault(400, "reconnect_google"))?;
    let owner = identity(data["access_token"].as_str().ok_or(UPSTREAM)?).await?;
    if v.linked() && !same(&v.owner, &owner) {
        return Err(Fault(409, "different_account"));
    }
    v = Vault {
        client: p.client,
        offset: p.offset,
        owner,
        web: true,
        renewal: None,
        refresh: refresh.into(),
        granted: scopes,
        checked: Some(now()),
        failed: false,
        expires: data["refresh_token_expires_in"]
            .as_i64()
            .and_then(|x| now().checked_add(x)),
        ..v
    };
    save(db, key, &v, prior).await?;
    redirect(if v.agents.is_empty() {
        "/agents/new"
    } else {
        "/"
    })
}
mod login;
use login::{can_login, finish_login, new_session, read_session, start_login};
pub async fn handle(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    url: &url::Url,
) -> Outcome<Response> {
    let path = url.path();
    let origin = url.origin().ascii_serialization();
    let post = path.starts_with("/setup/");
    if req.method() != if post { Method::Post } else { Method::Get } {
        return Err(Fault(405, "method_not_allowed"));
    }
    if let Some((mime, bytes)) = crate::agents::artwork(path) {
        return asset(mime, bytes);
    }
    match path {
        "/thumper.css" => return asset("text/css", include_bytes!("../style.css")),
        "/google-sign-in.svg" => {
            return asset("image/svg+xml", include_bytes!("../google-sign-in.svg"));
        }
        "/favicon.svg" => {
            return asset(
                "image/svg+xml",
                br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="8"/><path fill="none" stroke="#c2fb48" stroke-width="2.5" stroke-linejoin="round" d="M3 16H9L13 5 19 27 23 16H29"/></svg>"##,
            );
        }
        "/thumper_browser.js" => {
            return asset(
                "text/javascript",
                include_bytes!(concat!(env!("OUT_DIR"), "/thumper_browser.js")),
            );
        }
        "/thumper_browser_bg.wasm" => {
            return asset(
                "application/wasm",
                include_bytes!(concat!(env!("OUT_DIR"), "/thumper_browser_bg.wasm")),
            );
        }
        _ => {}
    }
    let key = password(env)?;
    let ctx = format!("session:{origin}");
    let fields = if post {
        form(req, &origin).await?
    } else {
        Fields::new()
    };
    let field = |s: &str| fields.get(s).map(String::as_str).ok_or(BAD);
    if matches!(path, "/setup/login" | "/setup/sign-in") {
        let ip = req.headers().get("CF-Connecting-IP")?.unwrap_or_default();
        if !env
            .rate_limiter("LIMITER")?
            .limit(format!("login:{}", digest(&ip)))
            .await?
            .success
        {
            return Err(Fault(429, "rate_limited"));
        }
        if path == "/setup/sign-in" {
            let (v, prior) = config(db, &key).await?;
            if !can_login(&v, env) {
                return Err(DENIED);
            }
            return start_login(
                &origin,
                &key,
                v.renewal_client().ok_or(DENIED)?,
                &prior,
                None,
            );
        }
        if !same(&key, field("password")?) {
            return Ok(page(ui::login(true, false))?.with_status(401));
        }
        init(db, env, &key).await?;
        return new_session(db, &key, &ctx, None).await;
    }
    let cookies = req.headers().get("Cookie")?.unwrap_or_default();
    if path == CALLBACK
        && url
            .query_pairs()
            .any(|(k, v)| k == "state" && v.starts_with("login_"))
    {
        return finish_login(url, db, &key, env, &cookies).await;
    }
    let Some(s) = read_session(&cookies, &key, &ctx) else {
        if post || path == CALLBACK {
            return Err(DENIED);
        }
        let google = config(db, &key)
            .await
            .is_ok_and(|(v, _)| can_login(&v, env));
        let mut response = page(ui::login(false, google))?;
        if path == "/oauth/authorize" {
            agent_auth::remember(&mut response, &key, &origin, url)?;
        }
        return Ok(response);
    };
    let sid = format!("session:{}", digest(&s.csrf));
    if get(db, &sid).await?.is_none() {
        return Err(DENIED);
    }
    if post && !same(field("csrf")?, &s.csrf) {
        return Err(DENIED);
    }
    if path == "/setup/logout" {
        change(db, "DELETE FROM settings WHERE id=?", &[js(&sid)]).await?;
        return cookie("", 0);
    }
    let (mut v, prior) = config(db, &key).await?;
    if let Some(subject) = &s.google
        && (v.login_disabled || v.login_subject.as_ref() != Some(subject))
    {
        return Err(DENIED);
    }
    if path == "/"
        && let Some(response) = agent_auth::resume(&cookies, &key, &origin)
    {
        return Ok(response);
    }
    let revision = digest(&prior);
    // OAuth and discovery legitimately change the vault during setup.
    // These two forms target an immutable, random draft ID. They still
    // require this session's CSRF token and a conditional save of the latest vault.
    if post
        && !matches!(path, "/setup/save-agent" | "/setup/cancel-agent")
        && field("revision")? != revision
    {
        return Err(STALE);
    }
    // The overview never contacts Google. A counter outage must leave the
    // rest of the dashboard usable, especially access management and revocation.
    let days = if path == "/"
        && url
            .query_pairs()
            .any(|(key, value)| key == "days" && value == "30")
    {
        30
    } else {
        7
    };
    let overview = if path == "/" && v.linked() && !v.agents.is_empty() {
        usage::load(db, &v, days, "").await.ok()
    } else {
        None
    };
    let render = |v: &Vault, view: &str, used: &BTreeMap<String, i64>, issued: Option<&str>| {
        page(ui::dashboard(
            ui::Screen {
                v,
                view,
                origin: &origin,
                csrf: &s.csrf,
                revision: &revision,
                used,
                issued,
                has_login: can_login(v, env),
            },
            days,
            overview.as_ref(),
        ))
    };
    match path {
        "/oauth/authorize" => {
            let params = oauth::fields(
                url.query()
                    .filter(|q| q.len() < 8192)
                    .ok_or(BAD)?
                    .as_bytes(),
            )
            .ok_or(BAD)?;
            let request = oauth::Request::parse(&key, &origin, &v, &params, now())
                .ok_or(Fault(400, "agent_request"))?;
            let agent = v.connections().find(|a| a.id() == request.id).ok_or(BAD)?;
            let review = seal(
                &key,
                &format!("approval:{origin}:{}:{revision}", s.csrf),
                &request,
            )
            .ok_or(CONFIG)?;
            page(ui::consent(
                agent,
                v.setups.iter().any(|draft| draft.agent.id() == request.id),
                &s.csrf,
                &revision,
                &review,
                request.destination(),
            ))
        }
        "/setup/consent" => {
            let request: oauth::Request = open(
                &key,
                &format!("approval:{origin}:{}:{revision}", s.csrf),
                field("review")?,
            )
            .ok_or(DENIED)?;
            let allow = match field("decision")? {
                "yes" => true,
                "no" => false,
                _ => return Err(BAD),
            };
            let target = request.decide(&mut v, allow, now()).ok_or(STALE)?;
            if allow {
                save(db, &key, &v, &prior).await?
            }
            page(ui::finish(&target, allow))
        }
        CALLBACK => callback(url, db, &key, &s, v, &prior).await,
        "/setup/enable-login" if v.linked() && s.google.is_none() && !can_login(&v, env) => {
            start_login(
                &origin,
                &key,
                v.renewal_client().ok_or(BAD)?,
                &prior,
                Some(digest(&s.csrf)),
            )
        }
        "/setup/disable-login" if v.linked() => {
            v.login_disabled = true;
            v.login_subject = None;
            save(db, &key, &v, &prior).await?;
            change(
                db,
                "DELETE FROM settings WHERE id LIKE ?",
                &[js("session:%")],
            )
            .await?;
            cookie("", 0)
        }
        "/setup/client" if v.linked() => {
            v.renewal = Some(
                Client::parse(field("client_id")?, field("client_secret")?)
                    .ok_or(Fault(400, "client"))?,
            );
            save(db, &key, &v, &prior).await?;
            redirect("/google")
        }
        "/setup/start" | "/setup/renew" | "/setup/offset" => {
            let offset = field("offset")?
                .parse::<i32>()
                .ok()
                .filter(|n| (-720..=840).contains(n))
                .ok_or(BAD)?;
            if path == "/setup/offset" {
                v.offset = offset;
                save(db, &key, &v, &prior).await?;
                return redirect("/google");
            }
            let client = if path == "/setup/renew" {
                v.renewal_client().ok_or(BAD)?.clone()
            } else {
                Client::parse(field("client_id")?, field("client_secret")?)
                    .ok_or(Fault(400, "client"))?
            };
            let pending = Pending {
                client,
                csrf: s.csrf,
                revision,
                offset,
                expires: now() + 600,
                state: random().ok_or(CONFIG)?,
                verifier: random().ok_or(CONFIG)?,
            };
            let encoded = seal(&key, "oauth", &pending).ok_or(STORE)?;
            change(
                db,
                "INSERT OR REPLACE INTO settings VALUES ('pending',?)",
                &[js(&encoded)],
            )
            .await?;
            redirect(pending.url(&origin).ok_or(CONFIG)?.as_str())
        }
        "/setup/check" if v.linked() => {
            match verify(&v).await {
                Ok(owner) if v.owner.is_empty() || same(&v.owner, &owner) => {
                    v.owner = owner;
                    v.checked = Some(now());
                    v.failed = false
                }
                _ => v.failed = true,
            }
            save(db, &key, &v, &prior).await?;
            redirect("/google")
        }
        "/reports" | "/reports.csv" | "/reports/updates" | "/setup/latest" if v.linked() => {
            let query: Fields = url.query_pairs().into_owned().collect();
            let updates = matches!(path, "/reports/updates" | "/setup/latest");
            let days = match query.get("days").map(String::as_str) {
                Some("30") => 30,
                None | Some("7") if !updates => 7,
                None => 30,
                _ => return Err(BAD),
            };
            let selected = query.get("agent").map(String::as_str).unwrap_or("");
            if !selected.is_empty() && (updates || !v.agents.iter().any(|a| a.id() == selected)) {
                return Err(BAD);
            }
            let mut report = usage::load(db, &v, days, selected).await?;
            if path == "/reports.csv" {
                let mut response = Response::ok(report.csv())?;
                let headers = response.headers_mut();
                headers.set("Content-Type", "text/csv; charset=utf-8")?;
                headers.set(
                    "Content-Disposition",
                    "attachment; filename=\"thumper-usage.csv\"",
                )?;
                return Ok(response);
            }
            if path == "/setup/latest" {
                if !env
                    .rate_limiter("LIMITER")?
                    .limit("owner-latest".into())
                    .await?
                    .success
                {
                    return Err(Fault(429, "rate_limited"));
                }
                report.freshness = Some(usage::latest(&v).await?);
            }
            let used = uses(db).await?;
            page(ui::report_page(
                &ui::Screen {
                    v: &v,
                    view: if updates {
                        "/reports/updates"
                    } else {
                        "/reports"
                    },
                    origin: &origin,
                    csrf: &s.csrf,
                    revision: &revision,
                    used: &used,
                    issued: None,
                    has_login: can_login(&v, env),
                },
                &report,
            ))
        }
        "/setup/access" if v.linked() => {
            let id = field("id")?;
            let agent = v.agents.iter_mut().find(|a| a.id() == id).ok_or(STALE)?;
            agent.access = Access::parse(&fields, "").ok_or(STALE)?;
            agent.access_updated = Some(now());
            save(db, &key, &v, &prior).await?;
            redirect(&format!("/agents/{id}?saved=1"))
        }
        _ if path.starts_with("/agents/setup/") && v.linked() => {
            let id = path.strip_prefix("/agents/setup/").ok_or(BAD)?;
            let setup = v
                .setups
                .iter()
                .find(|row| row.agent.id() == id)
                .ok_or(Fault(410, "agent_setup"))?;
            if url.query() == Some("status=1") {
                return Ok(Response::ok(if setup.verified {
                    "verified"
                } else {
                    "waiting"
                })?);
            }
            let screen = ui::Screen {
                v: &v,
                view: "/agents",
                origin: &origin,
                csrf: &s.csrf,
                revision: &revision,
                used: &BTreeMap::new(),
                issued: None,
                has_login: can_login(&v, env),
            };
            page(ui::setup_page(
                &screen,
                setup,
                url.query() == Some("test=1"),
            ))
        }
        _ if path.starts_with("/agents/") && path != "/agents/new" && v.linked() => {
            let id = path.strip_prefix("/agents/").ok_or(BAD)?;
            let agent = v
                .agents
                .iter()
                .find(|a| a.id() == id)
                .ok_or(Fault(404, "not_found"))?;
            let used = uses(db).await?;
            page(ui::agent_page(
                &ui::Screen {
                    v: &v,
                    view: path,
                    origin: &origin,
                    csrf: &s.csrf,
                    revision: &revision,
                    used: &used,
                    issued: None,
                    has_login: can_login(&v, env),
                },
                agent,
                url.query() == Some("saved=1"),
                url.query() == Some("connected=1"),
            ))
        }
        "/setup/profile" if v.linked() => {
            let profile = Profile::parse(&fields).ok_or(Fault(400, "profile"))?;
            if field("profile_only")? != "yes" {
                return Err(STALE);
            }
            v.profile_updated = Some(now());
            v.profile = profile;
            save(db, &key, &v, &prior).await?;
            redirect("/profile?saved=1")
        }
        "/setup/issue" => {
            if v.at_capacity() {
                return Err(Fault(409, "agent_limit"));
            }
            let kind = field("kind")?;
            let name = fields
                .get("name")
                .map(|n| n.trim())
                .filter(|n| !n.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    let base = crate::agents::find(kind).map_or(kind, |a| a.label());
                    let mut label = base.to_owned();
                    for i in 2..=vault::MAX_KEYS + 1 {
                        if !v.connections().any(|a| a.name == label) {
                            break;
                        }
                        label = format!("{base} {i}");
                    }
                    label
                });
            let access = Access::parse(&fields, "").ok_or(STALE)?;
            if !access.profile() && !access.readings_enabled() && !access.comparisons() {
                return Err(Fault(400, "empty_access"));
            }
            let token = v
                .begin_setup(&name, kind, now(), access)
                .ok_or(Fault(400, "agent"))?;
            save(db, &key, &v, &prior).await?;
            render(&v, "/issued", &BTreeMap::new(), Some(&token))
        }
        "/setup/save-agent" | "/setup/cancel-agent" if v.linked() => {
            let id = field("id")?;
            let commit = path == "/setup/save-agent";
            v.finish_setup(id, commit, now())
                .ok_or(Fault(409, "agent_setup"))?;
            save(db, &key, &v, &prior).await?;
            if commit {
                redirect(&format!("/agents/{id}?connected=1"))
            } else {
                redirect("/agents/new")
            }
        }
        "/setup/revoke" => {
            let id = field("id")?;
            let old = v.agents.len();
            v.agents.retain(|a| a.id() != id);
            if old == v.agents.len() {
                return Err(STALE);
            }
            save(db, &key, &v, &prior).await?;
            change(
                db,
                "DELETE FROM settings WHERE id=?",
                &[js(&format!("use:{id}"))],
            )
            .await?;
            usage::remove(db, Some(id)).await?;
            redirect("/agents")
        }
        "/setup/disconnect" => {
            if field("confirm")? != "yes" {
                return Err(BAD);
            }
            save(
                db,
                &key,
                &Vault {
                    login_disabled: true,
                    ..Default::default()
                },
                &prior,
            )
            .await?;
            change(
                db,
                "DELETE FROM settings WHERE id LIKE 'use:%' OR id LIKE 'session:%' OR id=?",
                &[js("pending")],
            )
            .await?;
            usage::remove(db, None).await?;
            cookie("", 0)
        }
        "/profile" => render(
            &v,
            if url.query() == Some("saved=1") {
                "/profile/saved"
            } else {
                path
            },
            &uses(db).await?,
            None,
        ),
        "/" => render(&v, path, &BTreeMap::new(), None),
        "/agents" | "/agents/new" | "/google" => render(&v, path, &uses(db).await?, None),
        _ => Err(Fault(404, "not_found")),
    }
}

//! Agent OAuth is independent of the owner's Google authorization.
//! Registrations are sealed, stateless and issuer-bound. Only the owner can
//! create a grant, and D1 compare-and-swap commits each exchange exactly once.
use crate::vault::{Agent, Vault, digest, open, random, same, seal};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use url::Url;

pub type Fields = BTreeMap<String, String>;
pub fn fields(body: &[u8]) -> Option<Fields> {
    let mut out = Fields::new();
    for (key, value) in url::form_urlencoded::parse(body) {
        if out.insert(key.into_owned(), value.into_owned()).is_some() {
            return None;
        }
    }
    Some(out)
}
fn slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}
pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && slug(id)
}
pub fn mcp_id(path: &str) -> Option<&str> {
    path.strip_prefix("/mcp/").filter(|id| valid_id(id))
}
fn issuer(origin: &str, id: Option<&str>) -> String {
    id.map_or_else(
        || origin.to_owned(),
        |id| format!("{origin}/connections/{id}"),
    )
}
pub fn metadata(origin: &str, id: Option<&str>) -> Value {
    let issuer = issuer(origin, id);
    let registration = id.map_or_else(
        || format!("{origin}/oauth/register"),
        |id| format!("{origin}/oauth/register/{id}"),
    );
    json!({"issuer":issuer, "authorization_endpoint":format!("{origin}/oauth/authorize"),
      "registration_endpoint":registration,"token_endpoint":format!("{origin}/oauth/token"),
      "authorization_response_iss_parameter_supported":true,
      "code_challenge_methods_supported":["S256"],"response_types_supported":["code"],
      "grant_types_supported":["authorization_code","refresh_token"],
      "scopes_supported":["thumper.read","offline_access"],
      "token_endpoint_auth_methods_supported":["none","client_secret_basic","client_secret_post"]})
}
pub fn protected(origin: &str, id: &str) -> Value {
    json!({"resource":format!("{origin}/mcp/{id}"),"authorization_servers":[issuer(origin,Some(id))],
        "bearer_methods_supported":["header"],"scopes_supported":["thumper.read","offline_access"]})
}

// Match the exact registered spelling as well as the client family. Never
// follow metadata, redirect or logo URLs supplied by a registration.
fn callback(kind: &str, uri: &str) -> bool {
    let Ok(url) = Url::parse(uri) else {
        return false;
    };
    if url.as_str() != uri
        || url.query().is_some()
        || url.fragment().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || uri.len() > 256
    {
        return false;
    }
    let local = url.scheme() == "http"
        && matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        && url.port().is_some_and(|p| p > 0);
    let path = url.path();
    match kind {
        "ChatGPT" => {
            uri == "https://chatgpt.com/connector_platform_oauth_redirect"
                || uri
                    .strip_prefix("https://chatgpt.com/connector/oauth/")
                    .is_some_and(slug)
        }
        "Claude Duet" => uri == "https://claude.ai/api/mcp/auth_callback",
        "Gemini" => ["r", "a"].iter().any(|prefix| {
            uri.strip_prefix(&format!(
                "https://oauth-redirect.googleusercontent.com/{prefix}/"
            ))
            .is_some_and(slug)
        }),
        "Codex" => {
            local && (path == "/callback" || path.strip_prefix("/callback/").is_some_and(slug))
        }
        "Hermes Agent" => local && path == "/callback",
        "OpenBot" => {
            (local && matches!(path, "/mcp-auth" | "/callback"))
                || matches!(
                    uri,
                    "https://openbot.run/mcp-sign-in/app"
                        | "https://openbot.run/mcp-sign-in/web"
                        | "https://openbot.run/oauth/mcp-callback"
                )
        }
        "Grok Bot" => matches!(
            uri,
            "https://www.cursor.com/agents/mcp/oauth/callback"
                | "http://localhost:8787/callback"
                | "cursor://anysphere.cursor-mcp/oauth/callback"
        ),
        _ => false,
    }
}
#[derive(Serialize, Deserialize)]
struct Registration {
    connection: Option<String>,
    redirects: Vec<String>,
    method: String,
    secret: Option<String>,
}
pub fn register(key: &str, origin: &str, connection: Option<&str>, body: &Value) -> Option<Value> {
    let redirects: Vec<String> = serde_json::from_value(body.get("redirect_uris")?.clone()).ok()?;
    let method = body
        .get("token_endpoint_auth_method")
        .map_or(Some("client_secret_basic"), Value::as_str)?;
    if connection.is_some_and(|id| !valid_id(id))
        || redirects.is_empty()
        || redirects.len() > 12
        || redirects.iter().map(String::len).sum::<usize>() > 1200
        || !crate::agents::APPS
            .iter()
            .any(|app| redirects.iter().all(|uri| callback(app.name, uri)))
        || !matches!(
            method,
            "none" | "client_secret_basic" | "client_secret_post"
        )
    {
        return None;
    }
    let secret = if method == "none" {
        None
    } else {
        Some(random()?)
    };
    let client = Registration {
        connection: connection.map(str::to_owned),
        redirects,
        method: method.to_owned(),
        secret: secret.as_deref().map(digest),
    };
    let id = seal(key, &format!("registration:{origin}"), &client)?;
    let mut v = json!({"client_id":id,"redirect_uris":client.redirects,"token_endpoint_auth_method":method,
        "grant_types":["authorization_code","refresh_token"],"response_types":["code"]});
    if let Some(s) = secret {
        v["client_secret"] = s.into();
        v["client_secret_expires_at"] = 0.into();
    }
    Some(v)
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Grant {
    pending: Option<Code>,
    active: Option<Tokens>,
}
#[derive(Serialize, Deserialize, Clone)]
struct Code {
    hash: String,
    challenge: String,
    redirect: String,
    client: String,
    resource: String,
    scope: String,
    expires: i64,
}
#[derive(Serialize, Deserialize, Clone)]
struct Tokens {
    access: String,
    refresh: String,
    client: String,
    resource: String,
    scope: String,
    access_until: i64,
    refresh_until: i64,
}
impl Grant {
    pub fn needs_login(&self, now: i64) -> bool {
        self.active.as_ref().is_some_and(|t| t.refresh_until <= now)
    }
    pub fn status(&self, now: i64) -> &'static str {
        match &self.active {
            None => "Awaiting sign-in",
            Some(t) if t.refresh_until <= now => "Sign in again",
            Some(_) => "Authorized",
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Request {
    pub id: String,
    issuer: String,
    code: Code,
    state: Option<String>,
}
fn scope(value: &str) -> bool {
    value
        .split_ascii_whitespace()
        .all(|s| matches!(s, "thumper.read" | "offline_access"))
}
impl Request {
    pub fn parse(key: &str, origin: &str, v: &Vault, f: &Fields, now: i64) -> Option<Self> {
        let client_id = f.get("client_id")?;
        let client: Registration = open(key, &format!("registration:{origin}"), client_id)?;
        let redirect = f.get("redirect_uri")?;
        let challenge = f.get("code_challenge")?;
        let state = f.get("state").cloned();
        let requested = f.get("scope").map(String::as_str).unwrap_or("thumper.read");
        if !v.linked()
            || f.get("response_type")? != "code"
            || f.get("code_challenge_method")? != "S256"
            || URL_SAFE_NO_PAD.decode(challenge).ok()?.len() != 32
            || !scope(requested)
            || state.as_ref().is_some_and(|s| s.len() > 2048)
            || !client.redirects.contains(redirect)
        {
            return None;
        }
        // Some clients omit RFC 8707 resource. A registration from discovery
        // already binds the connection. A root registration MUST send it.
        let bound = client
            .connection
            .as_ref()
            .map(|id| format!("{origin}/mcp/{id}"));
        let resource = f.get("resource").or(bound.as_ref())?;
        if bound.as_ref().is_some_and(|expected| resource != expected) {
            return None;
        }
        let id = resource
            .strip_prefix(&format!("{origin}/mcp/"))
            .filter(|s| valid_id(s))?;
        let a = v
            .connections()
            .find(|a| a.id() == id && a.oauth.is_some())?;
        if !callback(&a.kind, redirect) {
            return None;
        }
        let offline = requested
            .split_ascii_whitespace()
            .any(|s| s == "offline_access");
        Some(Self {
            id: id.into(),
            issuer: issuer(origin, client.connection.as_deref()),
            state,
            code: Code {
                hash: String::new(),
                challenge: challenge.clone(),
                redirect: redirect.clone(),
                client: digest(client_id),
                resource: resource.clone(),
                scope: if offline {
                    "thumper.read offline_access"
                } else {
                    "thumper.read"
                }
                .into(),
                expires: now + 300,
            },
        })
    }
    pub fn destination(&self) -> &str {
        &self.code.redirect
    }
    pub fn decide(mut self, v: &mut Vault, allow: bool, now: i64) -> Option<String> {
        if self.code.expires <= now || !v.linked() {
            return None;
        }
        let agent = v.connections_mut().find(|a| a.id() == self.id)?;
        let mut dest = Url::parse(&self.code.redirect).ok()?;
        if let Some(s) = self.state {
            dest.query_pairs_mut().append_pair("state", &s);
        }
        dest.query_pairs_mut().append_pair("iss", &self.issuer);
        if allow {
            let code = random()?;
            dest.query_pairs_mut().append_pair("code", &code);
            self.code.hash = digest(&code);
            self.code.expires = now + 90;
            agent.oauth.as_mut()?.pending = Some(self.code);
        } else {
            dest.query_pairs_mut().append_pair("error", "access_denied");
        }
        Some(dest.into())
    }
}

fn authenticate(key: &str, origin: &str, auth: Option<&str>, f: &Fields) -> Option<String> {
    let (id, secret, method) = if let Some(header) = auth {
        let (scheme, value) = header.split_once(' ')?;
        if !scheme.eq_ignore_ascii_case("Basic") || f.contains_key("client_secret") {
            return None;
        }
        let decoded = String::from_utf8(STANDARD.decode(value).ok()?).ok()?;
        let (id, secret) = decoded.split_once(':')?;
        if f.get("client_id").is_some_and(|s| s != id) {
            return None;
        }
        (
            id.to_owned(),
            Some(secret.to_owned()),
            "client_secret_basic",
        )
    } else {
        let secret = f.get("client_secret").cloned();
        let method = if secret.is_some() {
            "client_secret_post"
        } else {
            "none"
        };
        (f.get("client_id")?.clone(), secret, method)
    };
    let c: Registration = open(key, &format!("registration:{origin}"), &id)?;
    if method != c.method {
        return None;
    }
    if let Some(expected) = c.secret
        && !same(&expected, &digest(&secret?))
    {
        return None;
    }
    Some(digest(&id))
}

const ACCESS_TTL: i64 = 3600;
const REFRESH_TTL: i64 = 30 * 86400;
pub fn exchange(
    key: &str,
    origin: &str,
    v: &mut Vault,
    f: &Fields,
    auth: Option<&str>,
    now: i64,
) -> Option<Value> {
    if !v.linked() {
        return None;
    }
    let client = authenticate(key, origin, auth, f)?;
    let (grant, resource, scope, until) = {
        let mut grants = v.connections_mut().filter_map(|a| a.oauth.as_mut());
        match f.get("grant_type")?.as_str() {
            "authorization_code" => {
                let hash = digest(f.get("code")?);
                let g =
                    grants.find(|g| g.pending.as_ref().is_some_and(|c| same(&hash, &c.hash)))?;
                let c = g.pending.as_ref()?;
                let verifier = f.get("code_verifier")?;
                if c.expires <= now
                    || !same(&client, &c.client)
                    || f.get("redirect_uri").is_some_and(|r| r != &c.redirect)
                    || !(43..=128).contains(&verifier.len())
                    || !verifier
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b))
                    || !same(&digest(verifier), &c.challenge)
                {
                    return None;
                }
                let resource = c.resource.clone();
                let scope = c.scope.clone();
                (g, resource, scope, now + REFRESH_TTL)
            }
            "refresh_token" => {
                let hash = digest(f.get("refresh_token")?);
                let g =
                    grants.find(|g| g.active.as_ref().is_some_and(|t| same(&hash, &t.refresh)))?;
                let t = g.active.as_ref()?;
                if t.refresh_until <= now || !same(&client, &t.client) {
                    return None;
                }
                let resource = t.resource.clone();
                let scope = t.scope.clone();
                let until = t.refresh_until;
                (g, resource, scope, until)
            }
            _ => return None,
        }
    };
    if f.get("resource").is_some_and(|r| r != &resource)
        || f.get("scope").is_some_and(|s| {
            s.split_ascii_whitespace()
                .any(|p| !scope.split_ascii_whitespace().any(|x| p == x))
        })
    {
        return None;
    }
    let access = format!("tha_{}", random()?);
    let refresh = format!("thr_{}", random()?);
    let ttl = ACCESS_TTL.min(until - now);
    let response = json!({"access_token":access,"refresh_token":refresh,"token_type":"Bearer",
        "expires_in":ttl,"scope":scope,"resource":resource});
    if f["grant_type"] == "authorization_code" {
        grant.pending = None
    }
    grant.active = Some(Tokens {
        access: digest(&access),
        refresh: digest(&refresh),
        client,
        resource,
        scope,
        access_until: now + ttl,
        refresh_until: until,
    });
    // A new authorization replaces the previous client. It must prove
    // discovery again before an unfinished setup may be saved.
    if f["grant_type"] == "authorization_code" {
        let hash = digest(&access);
        for setup in &mut v.setups {
            if setup
                .agent
                .oauth
                .as_ref()
                .and_then(|g| g.active.as_ref())
                .is_some_and(|t| t.access == hash)
            {
                setup.verified = false;
            }
        }
    }
    Some(response)
}

pub fn bearer(header: &str) -> Option<&str> {
    let (scheme, value) = header.split_once(' ')?;
    let token = value.strip_prefix("tha_")?;
    (scheme.eq_ignore_ascii_case("Bearer") && token.len() == 43 && slug(token)).then_some(value)
}
pub fn authorize<'a>(v: &'a Vault, header: &str, resource: &str, now: i64) -> Option<&'a Agent> {
    if !v.linked() {
        return None;
    }
    let hash = digest(bearer(header)?);
    v.connections().find(|a| {
        a.oauth
            .as_ref()
            .and_then(|g| g.active.as_ref())
            .is_some_and(|t| {
                t.access_until > now && resource == t.resource && same(&hash, &t.access)
            })
    })
}

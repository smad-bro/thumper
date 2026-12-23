//! Public MCP discovery and client requests. No Google credentials or dashboard cookies.
use super::*;
use crate::oauth;
const RETURN: &str = "__Host-thumper-return";
const RESOURCE: &str = "/.well-known/oauth-protected-resource/mcp/";
fn registration_id(path: &str) -> Option<&str> {
    path.strip_prefix("/oauth/register/")
        .filter(|id| oauth::valid_id(id))
}
fn discovery_id(path: &str) -> Option<&str> {
    path.strip_prefix("/.well-known/oauth-authorization-server/connections/")
        .or_else(|| {
            path.strip_prefix("/connections/")?
                .strip_suffix("/.well-known/oauth-authorization-server")
        })
        .filter(|id| oauth::valid_id(id))
}
pub(in crate::runtime) fn public(path: &str) -> bool {
    matches!(
        path,
        "/.well-known/oauth-authorization-server" | "/oauth/register" | "/oauth/token"
    ) || path.strip_prefix(RESOURCE).is_some_and(oauth::valid_id)
        || registration_id(path).is_some()
        || discovery_id(path).is_some()
}
pub(in crate::runtime) async fn client(
    req: &mut Request,
    env: &Env,
    db: &D1Database,
    url: &url::Url,
) -> Outcome<Response> {
    let path = url.path();
    let origin = url.origin().ascii_serialization();
    if url.query().is_some() {
        return Err(BAD);
    }
    if path.starts_with("/.well-known/") || discovery_id(path).is_some() {
        if req.method() != Method::Get {
            return Err(Fault(405, "method_not_allowed"));
        }
        let metadata = match path.strip_prefix(RESOURCE) {
            Some(id) => oauth::protected(&origin, id),
            None => oauth::metadata(&origin, discovery_id(path)),
        };
        return Ok(reply(200, metadata)?);
    }
    if req.method() != Method::Post {
        return Err(Fault(405, "method_not_allowed"));
    }
    let ip = req.headers().get("CF-Connecting-IP")?.unwrap_or_default();
    if !env
        .rate_limiter("LIMITER")?
        .limit(format!("oauth:{}", digest(&ip)))
        .await?
        .success
    {
        return Err(Fault(429, "rate_limited"));
    }
    let key = password(env)?;
    let content = req.headers().get("Content-Type")?.unwrap_or_default();
    let mime = content.split(';').next().unwrap_or_default().trim();
    let body = bounded_body(req).await?;
    if path == "/oauth/register" || registration_id(path).is_some() {
        if !mime.eq_ignore_ascii_case("application/json") {
            return Err(BAD);
        }
        let data: Value = serde_json::from_slice(&body).map_err(|_| BAD)?;
        let registration = oauth::register(&key, &origin, registration_id(path), &data)
            .ok_or(Fault(400, "invalid_client_metadata"))?;
        return Ok(reply(201, registration)?);
    }
    if !mime.eq_ignore_ascii_case("application/x-www-form-urlencoded") {
        return Err(BAD);
    }
    let fields = oauth::fields(&body).ok_or(BAD)?;
    let header = req.headers().get("Authorization")?;
    let (mut v, prior) = config(db, &key).await?;
    let tokens = oauth::exchange(&key, &origin, &mut v, &fields, header.as_deref(), now())
        .ok_or(Fault(400, "invalid_grant"))?;
    save(db, &key, &v, &prior).await?;
    Ok(reply(200, tokens)?)
}

// Login always returns to /. Keep a short-lived, sealed request for this browser,
// never a caller-selected return URL. Validate it again before displaying consent.
pub(super) fn remember(r: &mut Response, key: &str, origin: &str, url: &url::Url) -> Outcome<()> {
    let q = url.query().filter(|q| q.len() < 2700).ok_or(BAD)?;
    let token = seal(key, &format!("resume:{origin}"), &(q, now() + 300)).ok_or(CONFIG)?;
    r.headers_mut().set(
        "Set-Cookie",
        &format!("{RETURN}={token}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=300"),
    )?;
    Ok(())
}
pub(super) fn resume(cookies: &str, key: &str, origin: &str) -> Option<Response> {
    let value = cookies
        .split(';')
        .find_map(|c| c.trim().strip_prefix(&format!("{RETURN}=")))?;
    let (query, until): (String, i64) = open(key, &format!("resume:{origin}"), value)?;
    if until <= now() {
        return None;
    }
    let mut r = redirect(&format!("/oauth/authorize?{query}")).ok()?;
    r.headers_mut()
        .set(
            "Set-Cookie",
            &format!("{RETURN}=; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=0"),
        )
        .ok()?;
    Some(r)
}

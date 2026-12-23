use super::*;
// Independent of the Google Health grant. A sign-in never asks for wearable scopes,
// a refresh token or permission to send results to a third party.
#[derive(serde::Serialize, serde::Deserialize)]
struct LoginAttempt {
    state: String,
    verifier: String,
    expires: i64,
    pairing: Option<String>,
    revision: String,
}

fn preset(env: &Env) -> Option<String> {
    env.secret("OWNER_EMAIL")
        .ok()
        .map(|v| v.to_string().trim().to_ascii_lowercase())
        .filter(|s| vault::gmail_address(s))
}
pub(super) fn can_login(v: &Vault, env: &Env) -> bool {
    v.linked()
        && v.renewal_client().is_some()
        && !v.login_disabled
        && (v.login_subject.is_some() || preset(env).is_some())
}

pub(super) fn start_login(
    origin: &str,
    key: &str,
    client: &Client,
    prior: &str,
    pairing: Option<String>,
) -> Outcome<Response> {
    let attempt = LoginAttempt {
        state: format!("login_{}", random().ok_or(CONFIG)?),
        verifier: random().ok_or(CONFIG)?,
        expires: now() + 600,
        pairing,
        revision: digest(prior),
    };
    let mut target =
        url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").map_err(|_| CONFIG)?;
    target.query_pairs_mut().extend_pairs([
        ("client_id", client.id.as_str()),
        ("redirect_uri", &format!("{origin}{CALLBACK}")),
        ("response_type", "code"),
        ("scope", "openid email"),
        ("state", &attempt.state),
        ("code_challenge", &digest(&attempt.verifier)),
        ("code_challenge_method", "S256"),
        ("access_type", "online"),
        ("prompt", "select_account"),
    ]);
    let blob = seal(key, &format!("login:{origin}"), &attempt).ok_or(CONFIG)?;
    let mut res = redirect(target.as_str())?;
    res.headers_mut().set(
        "Set-Cookie",
        &format!(
            "__Host-thumper-login={blob}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=600"
        ),
    )?;
    Ok(res)
}

pub(super) async fn finish_login(
    url: &url::Url,
    db: &D1Database,
    key: &str,
    env: &Env,
    cookies: &str,
) -> Outcome<Response> {
    let origin = url.origin().ascii_serialization();
    let attempt = cookies
        .split(';')
        .find_map(|s| s.trim().strip_prefix("__Host-thumper-login="))
        .and_then(|s| open::<LoginAttempt>(key, &format!("login:{origin}"), s))
        .ok_or(DENIED)?;
    let params: Fields = url.query_pairs().into_owned().collect();
    if now() >= attempt.expires || !same(&attempt.state, params.get("state").ok_or(DENIED)?) {
        return Err(DENIED);
    }
    let code = params.get("code").ok_or(Fault(400, "cancelled"))?;
    let (mut v, prior) = config(db, key).await?;
    if !same(&attempt.revision, &digest(&prior)) {
        return Err(STALE);
    }
    let ctx = format!("session:{origin}");
    let pairing = attempt.pairing.is_some();
    if let Some(binding) = attempt.pairing {
        // Linking a login requires the same still-active setup-password session that began it.
        let s = read_session(cookies, key, &ctx).ok_or(DENIED)?;
        if s.google.is_some()
            || v.login_subject.is_some()
            || !same(&digest(&s.csrf), &binding)
            || get(db, &format!("session:{binding}")).await?.is_none()
        {
            return Err(DENIED);
        }
    } else if !can_login(&v, env) {
        return Err(DENIED);
    }
    let client = v.renewal_client().ok_or(DENIED)?;
    let body = form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("code", code.as_str()),
            ("client_id", &client.id),
            ("client_secret", &client.secret),
            ("redirect_uri", &format!("{origin}{CALLBACK}")),
            ("grant_type", "authorization_code"),
            ("code_verifier", &attempt.verifier),
        ])
        .finish();
    let auth = exchange(&body).await.map_err(|_| Fault(403, "sign_in"))?;
    let token = auth["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(DENIED)?;
    // Use the provider's authenticated userinfo response. No unverified ID token claims.
    let init = RequestInit::new();
    init.headers
        .set("Authorization", &format!("Bearer {token}"))?;
    let profile = send(
        "https://openidconnect.googleapis.com/v1/userinfo",
        init,
        false,
    )
    .await?;
    let subject = vault::login_identity(
        &profile,
        v.login_subject.as_deref(),
        preset(env).as_deref(),
        pairing,
    )
    .ok_or(Fault(403, "sign_in"))?;
    if v.login_subject.is_none() {
        v.login_subject = Some(subject.clone());
        v.login_disabled = false;
        save(db, key, &v, &prior).await?;
    }
    let mut res = if pairing {
        redirect("/google")?
    } else {
        new_session(db, key, &ctx, Some(subject)).await?
    };
    res.headers_mut().append(
        "Set-Cookie",
        "__Host-thumper-login=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0",
    )?;
    Ok(res)
}
pub(super) fn read_session(cookies: &str, key: &str, ctx: &str) -> Option<Session> {
    cookies
        .split(';')
        .find_map(|c| c.trim().strip_prefix("__Host-thumper="))
        .and_then(|v| open::<Session>(key, ctx, v))
        .filter(|s| s.expires > now())
}

pub(super) async fn new_session(
    db: &D1Database,
    key: &str,
    ctx: &str,
    google: Option<String>,
) -> Outcome<Response> {
    let s = Session {
        google,
        csrf: random().ok_or(CONFIG)?,
        expires: now() + 1800,
    };
    let cookie_value = seal(key, ctx, &s).ok_or(CONFIG)?;
    change(
        db,
        "DELETE FROM settings WHERE id LIKE 'session:%' AND CAST(value AS INTEGER)<=?",
        &[JsValue::from_f64(now() as f64)],
    )
    .await?;
    change(
        db,
        "INSERT INTO settings VALUES (?,?)",
        &[
            js(&format!("session:{}", digest(&s.csrf))),
            js(&s.expires.to_string()),
        ],
    )
    .await?;
    cookie(&cookie_value, 1800)
}

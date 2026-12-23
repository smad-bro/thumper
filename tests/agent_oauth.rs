//! Exercise discovery through revocation with a synthetic vault. No network or Google data.
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use thumper::{
    oauth::{self, Fields, Request},
    sharing::Access,
    vault::{Vault, digest, random},
};

const ORIGIN: &str = "https://worker.example";
const ID: &str = "abcXYZ_123456789";
const CALLBACK: &str = "https://chatgpt.com/connector_platform_oauth_redirect";
const SECRET: &str = "synthetic-owner-secret";
const APPS: &[(&str, &str)] = &[
    ("ChatGPT", CALLBACK),
    ("Claude Duet", "https://claude.ai/api/mcp/auth_callback"),
    ("Codex", "http://127.0.0.1:45217/callback"),
    (
        "Gemini",
        "https://oauth-redirect.googleusercontent.com/r/test-app",
    ),
    ("Hermes Agent", "http://127.0.0.1:27890/callback"),
    ("OpenBot", "http://127.0.0.1:28417/mcp-auth"),
    (
        "Grok Bot",
        "https://www.cursor.com/agents/mcp/oauth/callback",
    ),
];
fn vault(kind: &str) -> Vault {
    let mut v = Vault {
        refresh: "synthetic".into(),
        ..Default::default()
    };
    v.prepare("Test", kind, 0, Access::readings(), ID).unwrap();
    v
}
fn request(callback: &str, method: &str, id: Option<&str>) -> (Fields, String, Option<String>) {
    let registration = oauth::register(
        SECRET,
        ORIGIN,
        id,
        &json!({"redirect_uris":[callback],"token_endpoint_auth_method":method}),
    )
    .unwrap();
    let verifier = random().unwrap();
    let f = Fields::from([
        ("response_type".into(), "code".into()),
        (
            "client_id".into(),
            registration["client_id"].as_str().unwrap().into(),
        ),
        ("redirect_uri".into(), callback.into()),
        ("code_challenge".into(), digest(&verifier)),
        ("code_challenge_method".into(), "S256".into()),
        ("state".into(), "hello + &?".into()),
        ("scope".into(), "thumper.read offline_access".into()),
    ]);
    (
        f,
        verifier,
        registration["client_secret"].as_str().map(str::to_owned),
    )
}
fn decide(v: &mut Vault, f: &Fields, allow: bool) -> Fields {
    let r = Request::parse(SECRET, ORIGIN, v, f, 100).unwrap();
    let dest = r.decide(v, allow, 101).unwrap();
    let url = url::Url::parse(&dest).unwrap();
    assert_eq!(dest.split('?').next().unwrap(), f["redirect_uri"]);
    let result = oauth::fields(url.query().unwrap().as_bytes()).unwrap();
    assert_eq!(result["state"], f["state"]);
    assert_eq!(result["iss"], format!("{ORIGIN}/connections/{ID}"));
    result
}
#[test]
fn discovery_and_read_only_session_per_client() {
    let resource = format!("{ORIGIN}/mcp/{ID}");
    let info = oauth::protected(ORIGIN, ID);
    let meta = oauth::metadata(ORIGIN, Some(ID));
    assert_eq!(info["resource"], resource);
    assert_eq!(info["authorization_servers"][0], meta["issuer"]);
    assert_eq!(
        meta["registration_endpoint"],
        format!("{ORIGIN}/oauth/register/{ID}")
    );
    for &(kind, callback) in APPS {
        let mut v = vault(kind);
        let method = match kind {
            "Gemini" => "client_secret_basic",
            "Claude Duet" => "client_secret_post",
            _ => "none",
        };
        let (mut f, verifier, secret) = request(callback, method, Some(ID));
        if kind != "Gemini" {
            f.insert("resource".into(), resource.clone());
        }
        let rejected = decide(&mut v, &f, false);
        assert_eq!(rejected["error"], "access_denied");
        assert!(!rejected.contains_key("code"));
        let code = decide(&mut v, &f, true)["code"].clone();
        let mut auth = None;
        let mut token = Fields::from([("client_id".into(), f["client_id"].clone())]);
        if let Some(s) = secret {
            if method == "client_secret_basic" {
                auth = Some(format!(
                    "Basic {}",
                    STANDARD.encode(format!("{}:{s}", token.remove("client_id").unwrap()))
                ));
            } else {
                token.insert("client_secret".into(), s);
            }
        }
        let exchange = |v: &mut Vault, fields: &Fields, now| {
            oauth::exchange(SECRET, ORIGIN, v, fields, auth.as_deref(), now)
        };
        let mut grant = token.clone();
        grant.extend([
            ("grant_type".into(), "authorization_code".into()),
            ("code".into(), code),
            ("redirect_uri".into(), callback.into()),
            ("code_verifier".into(), verifier),
            ("resource".into(), resource.clone()),
        ]);
        for (k, bad) in [
            ("redirect_uri", "https://evil.example"),
            ("code_verifier", &random().unwrap()),
            ("resource", ORIGIN),
            ("code", "invalid"),
        ] {
            let mut invalid = grant.clone();
            invalid.insert(k.into(), bad.into());
            assert!(exchange(&mut v, &invalid, 102).is_none());
        }
        if method != "none" {
            let mut bad = grant.clone();
            bad.remove("client_secret");
            assert!(oauth::exchange(SECRET, ORIGIN, &mut v, &bad, None, 102).is_none());
        }
        assert!(exchange(&mut v.clone(), &grant, 191).is_none());
        let first = exchange(&mut v, &grant, 105).unwrap();
        assert!(exchange(&mut v, &grant, 106).is_none());
        let header = format!("Bearer {}", first["access_token"].as_str().unwrap());
        let refresh = first["refresh_token"].as_str().unwrap();
        let serialized = serde_json::to_string(&v).unwrap();
        assert!(
            !serialized.contains(refresh)
                && !serialized.contains(first["access_token"].as_str().unwrap())
        );
        assert!(v.authorize(&header).is_none());
        assert!(oauth::authorize(&v, &header, ORIGIN, 107).is_none());
        assert!(oauth::authorize(&v, &header, &resource, 3705).is_none());
        assert_eq!(
            oauth::authorize(&v, &header, &resource, 107).unwrap().kind,
            kind
        );
        v.agents[0].access.sleep = false;
        assert!(
            !oauth::authorize(&v, &header, &resource, 107)
                .unwrap()
                .access
                .permits("sleep")
        );
        token.extend([
            ("grant_type".into(), "refresh_token".into()),
            ("refresh_token".into(), refresh.into()),
        ]);
        let second = exchange(&mut v, &token, 201).unwrap();
        assert!(exchange(&mut v, &token, 202).is_none());
        assert!(oauth::authorize(&v, &header, &resource, 203).is_none());
        let updated = format!("Bearer {}", second["access_token"].as_str().unwrap());
        assert!(oauth::authorize(&v, &updated, &resource, 203).is_some());
        token.insert(
            "refresh_token".into(),
            second["refresh_token"].as_str().unwrap().into(),
        );
        assert!(exchange(&mut v, &token, 105 + 30 * 86400).is_none());
        v.agents.clear();
        assert!(oauth::authorize(&v, &updated, &resource, 204).is_none());
        assert!(exchange(&mut v, &token, 205).is_none());
    }
}

#[test]
fn reject_unbound_or_ambiguous_requests() {
    let mut v = vault("ChatGPT");
    let (valid, _, _) = request(CALLBACK, "none", Some(ID));
    assert!(
        Request::parse(SECRET, ORIGIN, &v, &valid, 0)
            .unwrap()
            .decide(&mut v, true, 300)
            .is_none()
    );
    assert!(Request::parse("other", ORIGIN, &v, &valid, 0).is_none());
    assert!(Request::parse(SECRET, ORIGIN, &vault("Gemini"), &valid, 0).is_none());
    assert!(oauth::fields(b"resource=a&resource=b").is_none());
    assert!(
        v.prepare("Other", "ChatGPT", 0, Access::readings(), ID)
            .is_none()
    );
    for (k, value) in [
        ("code_challenge_method", "plain"),
        ("code_challenge", "x"),
        ("scope", "admin"),
        ("response_type", "token"),
        (
            "redirect_uri",
            "https://chatgpt.com/connector/oauth/different",
        ),
        ("resource", "https://worker.example/mcp/xyz1234567890123"),
    ] {
        let mut f = valid.clone();
        f.insert(k.into(), value.into());
        assert!(Request::parse(SECRET, ORIGIN, &v, &f, 0).is_none());
    }
    let (mut root, _, _) = request(CALLBACK, "none", None);
    assert!(Request::parse(SECRET, ORIGIN, &v, &root, 0).is_none());
    root.insert("resource".into(), format!("{ORIGIN}/mcp/{ID}"));
    assert!(Request::parse(SECRET, ORIGIN, &v, &root, 0).is_some());
}

#[test]
fn registration_pins_callbacks_and_rejects_arbitrary_destinations() {
    for uri in [
        "https://chatgpt.com.evil.example/connector_platform_oauth_redirect",
        "https://chatgpt.com@evil.example/connector_platform_oauth_redirect",
        "http://127.0.0.1.example:8080/callback",
        "http://127.1:8585/callback",
        "http://localhost:1234/callback?next=evil",
        "https://claude.ai/api/mcp/auth_callback#x",
        "https://oauth-redirect.googleusercontent.com/r/abc/more",
        "javascript:alert(1)",
    ] {
        assert!(oauth::register(SECRET, ORIGIN, None, &json!({"redirect_uris":[uri]})).is_none());
    }
    assert!(
        oauth::register(
            SECRET,
            ORIGIN,
            None,
            &json!({"redirect_uris":[CALLBACK,APPS[1].1]})
        )
        .is_none()
    );
    assert!(oauth::register(SECRET,ORIGIN,None,&json!({"redirect_uris":[APPS[6].1,"cursor://anysphere.cursor-mcp/oauth/callback","http://localhost:8787/callback"]})).is_some());
}

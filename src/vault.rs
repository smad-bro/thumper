//! Single-owner configuration. Only the encrypted document and key-use timestamps go to D1.
use crate::sharing::Access;
use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

pub const SCOPES: [&str; 3] = [
    "https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly",
    "https://www.googleapis.com/auth/googlehealth.sleep.readonly",
    "https://www.googleapis.com/auth/googlehealth.health_metrics_and_measurements.readonly",
];
pub const CALLBACK: &str = "/oauth/callback";
pub const MAX_KEYS: usize = 32;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Client {
    pub id: String,
    pub secret: String,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Agent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub oauth: Option<crate::oauth::Grant>,
    #[serde(default = "Access::readings")]
    pub access: Access,
    pub name: String,
    pub kind: String,
    pub digest: String,
    pub created: i64,
    #[serde(default)]
    pub access_updated: Option<i64>,
}
impl Agent {
    /// Keep stored identifiers and custom names intact when product labels change.
    pub fn display_name(&self) -> std::borrow::Cow<'_, str> {
        let (previous, current) = match self.kind.as_str() {
            "ChatGPT" => ("ChatGPT & Dots", "ChatGPT Dots"),
            "Claude Duet" => ("Claude & Duet", "Claude Duet"),
            _ => return self.name.as_str().into(),
        };
        if self.name == previous {
            return current.into();
        }
        if let Some(n) = self
            .name
            .strip_prefix(previous)
            .and_then(|s| s.strip_prefix(' '))
            && n.parse::<usize>()
                .is_ok_and(|i| (2..=MAX_KEYS).contains(&i) && i.to_string() == n)
        {
            return format!("{current} {n}").into();
        }
        self.name.as_str().into()
    }

    pub fn id(&self) -> &str {
        self.digest.get(..16).unwrap_or("")
    }
}
pub const SETUP_TTL: i64 = 30 * 60;

/// Drafts are separate from saved agents so old Workers and dashboard
/// features cannot treat an unfinished connection as a live credential.
#[derive(Serialize, Deserialize, Clone)]
pub struct Setup {
    pub agent: Agent,
    pub verified: bool,
}
impl Setup {
    pub fn expires(&self) -> i64 {
        self.agent.created.saturating_add(SETUP_TTL)
    }
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Vault {
    pub client: Client,
    pub refresh: String,
    pub owner: String,
    // Pre-permission Workers must fail closed if an operator rolls back.
    #[serde(rename = "scoped_agents", alias = "agents")]
    pub agents: Vec<Agent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub setups: Vec<Setup>,
    pub offset: i32,
    pub granted: Vec<String>,
    pub expires: Option<i64>,
    pub web: bool,
    // A web client may be staged before the current grant expires.
    #[serde(default)]
    pub renewal: Option<Client>,
    #[serde(default)]
    pub login_subject: Option<String>,
    #[serde(default)]
    pub login_disabled: bool,
    pub checked: Option<i64>,
    pub failed: bool,
}
#[derive(Serialize, Deserialize)]
pub struct Pending {
    pub client: Client,
    pub verifier: String,
    pub state: String,
    pub csrf: String,
    pub revision: String,
    pub offset: i32,
    pub expires: i64,
}
#[derive(Serialize, Deserialize)]
pub struct Session {
    #[serde(default)]
    pub google: Option<String>,
    pub csrf: String,
    pub expires: i64,
}
pub fn random() -> Option<String> {
    let mut bytes = [0; 32];
    getrandom::getrandom(&mut bytes).ok()?;
    Some(B64.encode(bytes))
}
pub fn digest(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}
pub fn same(a: &str, b: &str) -> bool {
    !a.is_empty() && bool::from(Sha256::digest(a.as_bytes()).ct_eq(&Sha256::digest(b.as_bytes())))
}
pub fn strong(password: &str) -> bool {
    (24..=256).contains(&password.len())
        && password.trim() == password
        && password.chars().all(|c| !c.is_control())
        && password
            .chars()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            >= 8
}
fn cipher(key: &str) -> Aes256Gcm {
    let mut k = Sha256::new();
    k.update(b"Thumper private configuration v1\0");
    k.update(key.as_bytes());
    Aes256Gcm::new(&k.finalize())
}
pub fn seal<T: Serialize>(key: &str, context: &str, data: &T) -> Option<String> {
    let mut iv = [0u8; 12];
    getrandom::getrandom(&mut iv).ok()?;
    let encoded = serde_json::to_vec(data).ok()?;
    let encrypted = cipher(key)
        .encrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: &encoded,
                aad: context.as_bytes(),
            },
        )
        .ok()?;
    let mut bytes = iv.to_vec();
    bytes.extend(encrypted);
    Some(B64.encode(bytes))
}
pub fn open<T: DeserializeOwned>(key: &str, context: &str, encoded: &str) -> Option<T> {
    let bytes = B64.decode(encoded).ok()?;
    let (iv, msg) = bytes.split_at_checked(12)?;
    let raw = cipher(key)
        .decrypt(
            Nonce::from_slice(iv),
            Payload {
                msg,
                aad: context.as_bytes(),
            },
        )
        .ok()?;
    serde_json::from_slice(&raw).ok()
}
impl Client {
    pub fn parse(id: &str, secret: &str) -> Option<Self> {
        let id = id.trim();
        let secret = secret.trim();
        let prefix = id.strip_suffix(".apps.googleusercontent.com")?;
        if !(8..=200).contains(&prefix.len())
            || !prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || !(10..=256).contains(&secret.len())
            || !secret.bytes().all(|b| b.is_ascii_graphic())
        {
            return None;
        }
        Some(Self {
            id: id.to_owned(),
            secret: secret.to_owned(),
        })
    }
}
impl Vault {
    pub fn connections(&self) -> impl Iterator<Item = &Agent> {
        self.agents
            .iter()
            .chain(self.setups.iter().map(|s| &s.agent))
    }
    pub fn connections_mut(&mut self) -> impl Iterator<Item = &mut Agent> {
        self.agents
            .iter_mut()
            .chain(self.setups.iter_mut().map(|s| &mut s.agent))
    }
    pub fn expire_setups(&mut self, at: i64) {
        self.setups.retain(|s| s.expires() > at);
    }
    pub fn at_capacity(&self) -> bool {
        self.agents.len() + self.setups.len() >= MAX_KEYS
    }
    pub fn begin_setup(
        &mut self,
        name: &str,
        kind: &str,
        now: i64,
        access: Access,
    ) -> Option<String> {
        self.expire_setups(now);
        let token = if crate::agents::find(kind)?.group == crate::agents::Group::OAuth {
            self.prepare(name, kind, now, access, random()?.get(..16)?)?;
            String::new()
        } else {
            self.issue(name, kind, now, access)?
        };
        let agent = self.agents.pop()?;
        self.setups.push(Setup {
            agent,
            verified: false,
        });
        Some(token)
    }
    pub fn finish_setup(&mut self, id: &str, save: bool, at: i64) -> Option<()> {
        self.expire_setups(at);
        let index = self.setups.iter().position(|s| s.agent.id() == id)?;
        if save && (!self.linked() || !self.setups[index].verified || self.agents.len() >= MAX_KEYS)
        {
            return None;
        }
        let setup = self.setups.remove(index);
        if save {
            self.agents.push(setup.agent)
        }
        Some(())
    }

    pub fn renewal_client(&self) -> Option<&Client> {
        self.renewal.as_ref().or(self.web.then_some(&self.client))
    }
    pub fn linked(&self) -> bool {
        !self.refresh.is_empty()
    }
    pub fn authorize(&self, header: &str) -> Option<&Agent> {
        let key = crate::protocol::bearer(header).ok()?;
        if !self.linked() {
            return None;
        }
        let hash = digest(key);
        self.connections()
            .find(|k| k.oauth.is_none() && bool::from(k.digest.as_bytes().ct_eq(hash.as_bytes())))
    }
    pub fn issue(&mut self, name: &str, kind: &str, now: i64, access: Access) -> Option<String> {
        if crate::agents::find(kind)?.group == crate::agents::Group::OAuth {
            return None;
        }
        let token = format!("thp_{}", random()?);
        self.add(Agent {
            access,
            name: name.trim().into(),
            kind: kind.into(),
            digest: digest(&token),
            created: now,
            access_updated: Some(now),
            oauth: None,
        })?;
        Some(token)
    }

    pub fn prepare(
        &mut self,
        name: &str,
        kind: &str,
        now: i64,
        access: Access,
        id: &str,
    ) -> Option<()> {
        if crate::agents::find(kind)?.group != crate::agents::Group::OAuth
            || !crate::oauth::valid_id(id)
        {
            return None;
        }
        // The public connection ID is shorter than any key digest, even on older Workers.
        self.add(Agent {
            access,
            name: name.trim().into(),
            kind: kind.into(),
            digest: id.into(),
            created: now,
            access_updated: Some(now),
            oauth: Some(Default::default()),
        })
    }

    fn add(&mut self, agent: Agent) -> Option<()> {
        if !self.linked()
            || agent.name.is_empty()
            || agent.name.chars().count() > 48
            || agent.name.chars().any(char::is_control)
            || self.at_capacity()
            || self.connections().any(|a| a.id() == agent.id())
        {
            return None;
        }
        self.agents.push(agent);
        Some(())
    }
}
impl Pending {
    pub fn url(&self, origin: &str) -> Option<Url> {
        let mut url = Url::parse("https://accounts.google.com/o/oauth2/v2/auth").ok()?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", self.client.id.as_str()),
            ("redirect_uri", &format!("{origin}{CALLBACK}")),
            ("response_type", "code"),
            ("scope", &SCOPES.join(" ")),
            ("state", &self.state),
            ("code_challenge", &digest(&self.verifier)),
            ("code_challenge_method", "S256"),
            ("access_type", "offline"),
            ("prompt", "consent select_account"),
        ]);
        Some(url)
    }
    pub fn valid(&self, session: &Session, state: &str, revision: &str, now: i64) -> bool {
        self.expires > now
            && session.expires > now
            && same(&session.csrf, &self.csrf)
            && same(state, &self.state)
            && self.revision == revision
    }
}
pub fn granted(scopes: &str) -> Option<Vec<String>> {
    let names: Vec<String> = scopes.split_whitespace().map(str::to_owned).collect();
    (!names.is_empty() && names.iter().all(|s| SCOPES.contains(&s.as_str()))).then_some(names)
}
pub fn gmail_address(s: &str) -> bool {
    s.strip_suffix("@gmail.com").is_some_and(|name| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.')
    })
}
/// A preset may bootstrap exactly one Google-hosted Gmail address. Once bound,
/// only the provider's immutable subject is used, even if an email changes.
pub fn login_identity(
    profile: &serde_json::Value,
    bound: Option<&str>,
    preset: Option<&str>,
    pairing: bool,
) -> Option<String> {
    let sub = profile["sub"]
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 255)?;
    let hash = digest(&format!("google-login:{sub}"));
    if let Some(subject) = bound {
        return (!pairing && same(&hash, subject)).then_some(hash);
    }
    if let Some(expected) = preset {
        let actual = profile["email"].as_str()?.to_ascii_lowercase();
        if !gmail_address(expected)
            || !same(&actual, expected)
            || profile["email_verified"].as_bool() != Some(true)
        {
            return None;
        }
    } else if !pairing {
        return None;
    }
    Some(hash)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encryption_binds_purpose_and_secret() {
        let encoded = seal("key", "config", &"sensitive").unwrap();
        assert_ne!(encoded, seal("key", "config", &"sensitive").unwrap());
        assert_eq!(
            open::<String>("key", "config", &encoded).as_deref(),
            Some("sensitive")
        );
        assert!(open::<String>("key", "cookie", &encoded).is_none());
        assert!(open::<String>("other", "config", &encoded).is_none());
        assert!(open::<String>("key", "config", "YQ").is_none());
    }
    #[test]
    fn google_login_is_closed_until_paired_and_pinned() {
        let mut p = serde_json::json!({"sub":"subject-one","email":"owner@gmail.com","email_verified":true});
        assert!(login_identity(&p, None, None, false).is_none());
        assert!(login_identity(&p, None, Some("else@gmail.com"), false).is_none());
        assert!(login_identity(&p, None, Some("owner@example.org"), false).is_none());
        let pin = login_identity(&p, None, Some("owner@gmail.com"), false).unwrap();
        assert_eq!(login_identity(&p, None, None, true), Some(pin.clone()));
        p["email_verified"] = serde_json::json!(false);
        assert!(login_identity(&p, None, Some("owner@gmail.com"), false).is_none());
        p["email"] = serde_json::json!("changed@example.org");
        assert!(login_identity(&p, Some(&pin), None, false).is_some());
        p["sub"] = serde_json::json!("different-account");
        assert!(login_identity(&p, Some(&pin), None, false).is_none());
        assert!(login_identity(&p, Some(&pin), None, true).is_none());
    }
    #[test]
    fn staging_a_client_preserves_the_current_grant() {
        let mut v = Vault {
            client: Client {
                id: "old".into(),
                secret: "previous".into(),
            },
            refresh: "grant".into(),
            ..Default::default()
        };
        assert!(v.renewal_client().is_none());
        v.renewal = Some(Client {
            id: "new".into(),
            secret: "next".into(),
        });
        assert_eq!(v.renewal_client().unwrap().id, "new");
        assert_eq!(v.client.id, "old");
        assert_eq!(v.refresh, "grant");
    }
    #[test]
    fn separate_agent_access() {
        let mut v = Vault {
            refresh: "demo".into(),
            ..Default::default()
        };
        let a = v.issue("First", "MCP", 0, Access::readings()).unwrap();
        let b = v.issue("Second", "Muse", 0, Access::readings()).unwrap();
        let auth = |token: &str| format!("Bearer {token}");
        assert!(v.authorize(&auth(&a)).is_some());
        assert!(!serde_json::to_string(&v).unwrap().contains(&a));
        v.agents.remove(0);
        assert!(v.authorize(&auth(&a)).is_none());
        assert!(v.authorize(&auth(&b)).is_some());
        assert!(v.issue("", "REST", 0, Access::readings()).is_none());
        assert!(v.issue("test", "invalid", 0, Access::readings()).is_none());
    }
    #[test]
    fn login_and_callback_binding() {
        let s = Session {
            google: None,
            csrf: "s".into(),
            expires: 10,
        };
        let p = Pending {
            client: Client::parse("123456789.apps.googleusercontent.com", "private_example")
                .unwrap(),
            csrf: "s".into(),
            state: "a".into(),
            revision: "r".into(),
            verifier: "verifier".into(),
            offset: 0,
            expires: 9,
        };
        assert!(p.valid(&s, "a", "r", 8));
        assert!(!p.valid(&s, "a", "r", 9));
        assert!(!p.valid(&s, "b", "r", 7));
        assert!(!p.valid(&s, "a", "replaced", 7));
        assert!(!p.valid(
            &Session {
                google: None,
                csrf: "no".into(),
                expires: 10
            },
            "a",
            "r",
            8
        ));
        let u = p.url("https://example.org").unwrap();
        assert!(!u.as_str().contains("private_example"));
        assert!(!u.as_str().contains("verifier"));
        assert!(
            u.query_pairs()
                .any(|(k, v)| k == "redirect_uri" && v == "https://example.org/oauth/callback")
        );
    }
    #[test]
    fn reject_unexpected_scope() {
        assert!(granted("email").is_none());
        assert!(granted("").is_none());
        assert!(granted(&format!("{} write", SCOPES[0])).is_none());
        assert!(granted(SCOPES[1]).is_some());
    }
}

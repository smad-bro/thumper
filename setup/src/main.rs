#![forbid(unsafe_code)]
//! Native bootstrap. This runs only on the operator's computer.
mod deploy;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::OpenOptionsExt,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};
use url::Url;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const READ: [&str; 3] = [
    "https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly",
    "https://www.googleapis.com/auth/googlehealth.sleep.readonly",
    "https://www.googleapis.com/auth/googlehealth.health_metrics_and_measurements.readonly",
];
fn random() -> Result<String> {
    let mut b = [0; 32];
    getrandom::fill(&mut b).map_err(|_| "secure randomness unavailable")?;
    Ok(B64.encode(b))
}
fn private_file(path: &str, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .mode(0o600)
        .create_new(true)
        .write(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
fn key(path: &str) -> Result<()> {
    let token = format!("thp_{}", random()?);
    private_file(path, token.as_bytes())?;
    println!("{}", B64.encode(Sha256::digest(token.as_bytes())));
    Ok(())
}
fn reply(stream: &mut TcpStream, code: &str, extra: &str, body: &str) -> Result<()> {
    write!(
        stream,
        "HTTP/1.1 {code}\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'; base-uri 'none'\r\nReferrer-Policy: no-referrer\r\nContent-Type: text/html; charset=utf-8\r\n{extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    Ok(())
}
fn read_path(s: &mut TcpStream, host: &str) -> Option<String> {
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    let mut lines = BufReader::new(s.take(16384)).lines();
    let line = lines.next()?.ok()?;
    let mut fields = line.split_whitespace();
    if fields.next()? != "GET" {
        return None;
    }
    let path = fields.next()?;
    if !path.starts_with('/') || path.starts_with("//") {
        return None;
    }
    let mut valid_host = false;
    for l in lines {
        let l = l.ok()?;
        if l.is_empty() {
            return valid_host.then(|| path.to_owned());
        }
        if let Some((k, v)) = l.split_once(':')
            && k.eq_ignore_ascii_case("host")
        {
            valid_host = v.trim() == host;
        }
    }
    None
}
fn param(u: &Url, key: &str) -> Option<String> {
    let mut values = u.query_pairs().filter(|(k, _)| k == key);
    let v = values.next()?.1.into_owned();
    (values.next().is_none() && !v.is_empty()).then_some(v)
}
fn accept(listener: TcpListener, auth: Url, state: &str) -> Result<(TcpStream, String)> {
    let host = listener.local_addr()?.to_string();
    let path = format!("/start/{}", random()?);
    println!("Open http://{host}{path} in your browser within 10 minutes.");
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + Duration::from_secs(600);
    let mut started = false;
    while Instant::now() < deadline {
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                sleep(Duration::from_millis(60));
                continue;
            }
            Err(e) => return Err(e.into()),
        };
        let Some(p) = read_path(&mut stream, &host) else {
            continue;
        };
        if p == path {
            let body = format!(
                r#"<!doctype html><meta charset="utf-8"><title>Connect Thumper</title><main><h1>Connect Thumper</h1>
 <p>Thumper reads wearable activity, workouts, sleep, heart rate, HRV and related measurements for your own reports. It cannot change Google Health data.</p>
 <p>This setup checks your Google Health connection and saves credentials locally for transfer to your private Cloudflare Worker. Google processes queries and Cloudflare processes results on demand. Thumper keeps no health history. Anyone you give an agent key can retrieve those summaries, and the receiving service may retain them.</p>
 <p>Grant only the categories you want. Disconnect in Google Account connections and remove your Worker secrets and local files to stop access. Using Thumper is subject to the Google Health API Developer and User Data Policy, including Limited Use.</p>
 <p><a href="{path}/authorize">Continue to Google to choose permissions</a></p></main>"#
            );
            reply(&mut stream, "200 OK", "", &body)?;
        } else if p == format!("{path}/authorize") {
            started = true;
            reply(
                &mut stream,
                "302 Found",
                &format!("Location: {auth}\r\n"),
                "",
            )?;
        } else if started && p.starts_with("/?") {
            let callback = Url::parse(&format!("http://{host}{p}"))?;
            if param(&callback, "state").as_deref() == Some(state) {
                if let Some(code) = param(&callback, "code") {
                    return Ok((stream, code));
                }
                reply(
                    &mut stream,
                    "400 Bad Request",
                    "",
                    "Authorization cancelled. Close this tab.",
                )?;
                return Err("Google authorization declined".into());
            }
            reply(&mut stream, "403 Forbidden", "", "Invalid session.")?;
        } else {
            let _ = reply(&mut stream, "404 Not Found", "", "Not found");
        }
    }
    Err("Authorization timed out".into())
}
fn connect(client: &str, output: &str) -> Result<()> {
    if Path::new(output).exists() {
        return Err("Use a fresh output path".into());
    }
    let doc: Value = serde_json::from_slice(&fs::read(client)?)?;
    let installed = &doc["installed"];
    let id = installed["client_id"]
        .as_str()
        .filter(|s| s.ends_with(".apps.googleusercontent.com"))
        .ok_or("Expected Google desktop app JSON")?;
    let secret = installed["client_secret"]
        .as_str()
        .ok_or("No client secret")?;
    let state = random()?;
    let verifier = random()?;
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let redirect = format!("http://{}/", listener.local_addr()?);
    let mut auth = Url::parse("https://accounts.google.com/o/oauth2/v2/auth")?;
    auth.query_pairs_mut().extend_pairs([
        ("client_id", id),
        ("redirect_uri", redirect.as_str()),
        ("response_type", "code"),
        ("scope", &READ.join(" ")),
        ("state", &state),
        ("code_challenge", &challenge),
        ("code_challenge_method", "S256"),
        ("access_type", "offline"),
        ("prompt", "consent select_account"),
    ]);
    let (mut stream, code) = accept(listener, auth, &state)?;
    let http: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .max_redirects(0)
        .build()
        .into();
    let token: Value = http
        .post("https://oauth2.googleapis.com/token")
        .send_form([
            ("client_id", id),
            ("client_secret", secret),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &redirect),
            ("grant_type", "authorization_code"),
        ])?
        .body_mut()
        .read_json()?;
    let grant = token["scope"].as_str().unwrap_or_default();
    if !grant.split_whitespace().any(|s| READ.contains(&s))
        || grant.split_whitespace().any(|s| !READ.contains(&s))
    {
        return Err("Unexpected grant. Revoke the app and retry with read-only access.".into());
    }
    let access = token["access_token"]
        .as_str()
        .ok_or("Missing access token")?;
    let refresh = token["refresh_token"]
        .as_str()
        .ok_or("Missing offline grant")?;
    let check = http
        .get("https://health.googleapis.com/v4/users/me/identity")
        .header("Authorization", format!("Bearer {access}"))
        .call();
    if !check.is_ok_and(|r| r.status().is_success()) {
        reply(
            &mut stream,
            "400 Bad Request",
            "",
            "Google Health is not linked. Sign in to the Google Health mobile app with the same account and try again.",
        )?;
        return Err(
            "Google Health identity check failed. Check the account in the mobile app.".into(),
        );
    }
    let data =
        json!({"GOOGLE_CLIENT_ID":id,"GOOGLE_CLIENT_SECRET":secret,"GOOGLE_REFRESH_TOKEN":refresh});
    private_file(output, &serde_json::to_vec(&data)?)?;
    reply(
        &mut stream,
        "200 OK",
        "",
        "<title>Thumper connected</title><h1>Google Health connected</h1><p>Authorization verified. You can close this tab.</p>",
    )?;
    println!(
        "Identity verified. Saved the offline grant with owner-only permissions. Granted {} read-only categories.",
        grant.split_whitespace().count()
    );
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, file] if cmd == "key" => key(file),
        [cmd, client, out] if cmd == "connect" => connect(client, out),
        [cmd, rest @ ..] if cmd == "deploy" || cmd == "update" => deploy::run(rest, cmd == "update"),
        _ => Err("Usage: thumper-setup key <new-key-file> | connect <desktop-client.json> <new-secrets.json> | deploy|update <account-id> <worker> <utc-offset-min> <secrets.json> <digests.txt>".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_ambiguous_callback() {
        let u = Url::parse("http://127.0.0.1/?state=a&state=b&code=test").unwrap();
        assert!(param(&u, "state").is_none());
        assert_eq!(param(&u, "code").as_deref(), Some("test"));
    }
    #[test]
    fn read_only() {
        assert!(READ.iter().all(|s| s.ends_with(".readonly")))
    }
}

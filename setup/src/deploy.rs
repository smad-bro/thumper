//! Publish the explicit two-file worker bundle. Never upload the repository, setup binary, or plaintext agent key.
use super::{Result, random};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde_json::{Value, json};
use std::{env, fs, io::Write, time::Duration};

fn target(account: &str, name: &str) -> Result<String> {
    if account.len() != 32
        || !account.bytes().all(|b| b.is_ascii_hexdigit())
        || name.is_empty()
        || name.len() > 63
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("Invalid account ID or Worker name".into());
    }
    Ok(format!(
        "https://api.cloudflare.com/client/v4/accounts/{account}/workers/scripts/{name}"
    ))
}
fn bindings(offset: &str, credentials: &str, digests: &str) -> Result<Value> {
    let offset: i32 = offset.parse()?;
    if !(-720..=840).contains(&offset) {
        return Err("Invalid UTC offset".into());
    }
    let mut m: Value = serde_json::from_str(include_str!("../../worker.json"))?;
    let b = m["bindings"].as_array_mut().ok_or("Missing bindings")?;
    b.push(json!({"name":"UTC_OFFSET_MINUTES","type":"plain_text","text":offset.to_string()}));
    let hashes = fs::read_to_string(digests)?;
    let keys: Vec<_> = hashes.split_whitespace().collect();
    if keys.is_empty()
        || keys.len() > 32
        || keys
            .iter()
            .any(|s| !B64.decode(s).is_ok_and(|b| b.len() == 32))
    {
        return Err("Expected one SHA-256 agent key digest per line".into());
    }
    b.push(json!({"name":"AGENT_DIGESTS","type":"secret_text","text":keys.join(",")}));
    let doc: Value = serde_json::from_slice(&fs::read(credentials)?)?;
    for name in [
        "GOOGLE_CLIENT_ID",
        "GOOGLE_CLIENT_SECRET",
        "GOOGLE_REFRESH_TOKEN",
    ] {
        let text = doc[name]
            .as_str()
            .filter(|v| !v.is_empty())
            .ok_or("Missing Google credential")?;
        b.push(json!({"name":name,"type":"secret_text","text":text}));
    }
    Ok(m)
}
fn part(out: &mut Vec<u8>, boundary: &str, name: &str, mime: &str, data: &[u8]) -> Result<()> {
    write!(
        out,
        "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"; filename=\"{name}\"\r\nContent-Type: {mime}\r\n\r\n"
    )?;
    out.extend_from_slice(data);
    out.extend_from_slice(b"\r\n");
    Ok(())
}
fn verify(mut r: ureq::http::Response<ureq::Body>) -> Result<()> {
    let status = r.status();
    if status.is_success() && r.body_mut().read_json::<Value>()?["success"] == true {
        return Ok(());
    }
    Err(
        format!("Cloudflare request failed ({status}). Check token permissions and configuration.")
            .into(),
    )
}
pub fn run(args: &[String], update: bool) -> Result<()> {
    let [account, name, offset, credentials, digests] = args else {
        return Err(
            "Expected ACCOUNT_ID WORKER UTC_OFFSET_MINUTES credentials.json digests.txt".into(),
        );
    };
    let url = target(account, name)?;
    let auth = format!("Bearer {}", env::var("CLOUDFLARE_API_TOKEN")?);
    let http: ureq::Agent = ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(60)))
        .http_status_as_error(false)
        .build()
        .into();
    let check = http
        .get(format!("{url}/settings"))
        .header("Authorization", &auth)
        .call()?;
    match (check.status().as_u16(), update) {
        (404, false) | (200, true) => {}
        (200, false) => {
            return Err("Worker exists. Use update only for a dedicated Thumper Worker.".into());
        }
        (404, true) => return Err("Worker does not exist. Use deploy first.".into()),
        _ => {
            return Err(
                "Could not verify destination. Check the Cloudflare account and API token.".into(),
            );
        }
    }
    let metadata = bindings(offset, credentials, digests)?;
    let boundary = random()?;
    let mut body = vec![];
    part(
        &mut body,
        &boundary,
        "metadata",
        "application/json",
        &serde_json::to_vec(&metadata)?,
    )?;
    for (file, mime) in [
        ("index.js", "application/javascript+module"),
        ("index_bg.wasm", "application/wasm"),
    ] {
        part(
            &mut body,
            &boundary,
            file,
            mime,
            &fs::read(format!("build/{file}"))?,
        )?;
    }
    write!(&mut body, "--{boundary}--\r\n")?;
    verify(
        http.put(&url)
            .header("Authorization", &auth)
            .header(
                "Content-Type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .send(body.as_slice())?,
    )?;
    verify(
        http.post(format!("{url}/subdomain"))
            .header("Authorization", &auth)
            .send_json(json!({"enabled":true,"previews_enabled":false}))?,
    )?;
    println!(
        "Deployed {name}. Find the HTTPS endpoint in Workers & Pages. Authentication is required for all routes."
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn destination_is_fixed() {
        let a = "a".repeat(32);
        assert!(target(&a, "../other").is_err());
        assert!(target("example.com", "my-app").is_err());
        assert!(
            target(&a, "thumper")
                .unwrap()
                .starts_with("https://api.cloudflare.com/client/v4/accounts/")
        );
    }
}

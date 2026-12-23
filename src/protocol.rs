//! Auth and request validation shared by REST and stateless MCP.
use crate::health::METRICS;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// RFC 9110 authentication schemes are case-insensitive. Keep the key exact.
/// These codes describe the envelope only. Never echo header values.
pub fn bearer(header: &str) -> Result<&str, &'static str> {
    if header.is_empty() {
        return Err("missing_authorization");
    }
    let (scheme, rest) = header.split_once(' ').ok_or("expected_bearer")?;
    if !scheme.eq_ignore_ascii_case("Bearer") {
        return Err("expected_bearer");
    }
    let key = rest.trim_start_matches(' ');
    if key
        .split_once(' ')
        .is_some_and(|(s, _)| s.eq_ignore_ascii_case("Bearer"))
    {
        return Err("duplicate_bearer");
    }
    let value = key.strip_prefix("thp_").ok_or("invalid_key_format")?;
    if value.len() != 43
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err("invalid_key_format");
    }
    Ok(key)
}

pub fn authorized(header: &str, digests: &str) -> bool {
    let Ok(key) = bearer(header) else {
        return false;
    };
    let hash = B64.encode(Sha256::digest(key.as_bytes()));
    let mut good = 0u8;
    for d in digests.split(',').take(32) {
        good |= hash.as_bytes().ct_eq(d.trim().as_bytes()).unwrap_u8()
    }
    good == 1
}

pub fn rpc_error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
pub fn rpc_ok(id: &Value, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}
pub fn tool_result(id: &Value, data: &Value, failed: bool) -> Value {
    rpc_ok(
        id,
        json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":failed}),
    )
}
pub enum Action {
    Reply(Value),
    Accepted,
    Read { id: Value, args: Value },
}
pub fn rpc(input: &Value) -> Action {
    use Action::*;
    let id = &input["id"];
    let Some(method) = input["method"]
        .as_str()
        .filter(|_| input["jsonrpc"] == "2.0")
    else {
        return Reply(rpc_error(&Value::Null, -32600, "Invalid Request"));
    };
    if input.get("id").is_none() {
        return Accepted;
    }
    if !(id.is_i64() || id.is_string()) {
        return Reply(rpc_error(&Value::Null, -32600, "Invalid id"));
    }
    match method {
        "initialize" => {
            let requested = input["params"]["protocolVersion"].as_str().unwrap_or("");
            let v = match requested {
                "2025-03-26" | "2025-06-18" | "2025-11-25" => requested,
                _ => "2025-11-25",
            };
            Reply(rpc_ok(
                id,
                json!({"protocolVersion":v,"capabilities":{"tools":{}},"serverInfo":{"name":"thumper","version":env!("CARGO_PKG_VERSION")}}),
            ))
        }
        "ping" => Reply(rpc_ok(id, json!({}))),
        "tools/list" => Reply(rpc_ok(
            id,
            json!({"tools":[{
            "name":"get_health","description":"Read private wearable summaries by day. Only request data the owner asks for. Recovery and trends return observations, not scores. Missing data is unknown.",
            "inputSchema":{"type":"object","additionalProperties":false,"required":["metric"],"properties":{
            "metric":{"type":"string","enum":METRICS},"days":{"type":"integer","minimum":1,"maximum":30},
            "until":{"type":"string","description":"Inclusive final date YYYY-MM-DD, default today in the configured UTC offset."}}},
            "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":true}
            }]}),
        )),
        "tools/call" if input["params"]["name"] == "get_health" => Read {
            id: id.clone(),
            args: input["params"]["arguments"].clone(),
        },
        "tools/call" => Reply(rpc_error(id, -32602, "Unknown tool")),
        _ => Reply(rpc_error(id, -32601, "Method not found")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fail_closed() {
        let token = format!("thp_{}", "x".repeat(43));
        let digest = B64.encode(Sha256::digest(token.as_bytes()));
        assert!(authorized(
            &format!("Bearer {token}"),
            &format!("wrong,{digest}")
        ));
        for h in ["", "Bearer ", "Basic abc", "Bearer thp_abc", &token] {
            assert!(!authorized(h, &digest))
        }
        assert!(!authorized(&format!("Bearer {token}"), ""));
        assert!(authorized(&format!("bearer   {token}"), &digest));
        assert_eq!(bearer(""), Err("missing_authorization"));
        assert_eq!(
            bearer(&format!("Bearer Bearer {token}")),
            Err("duplicate_bearer")
        );
        assert_eq!(
            bearer(&format!("Bearer {token},another")),
            Err("invalid_key_format")
        );
        assert_eq!(bearer("Basic hidden"), Err("expected_bearer"));
    }
    #[test]
    fn mcp_protocol() {
        let Action::Reply(v) = rpc(&json!({"jsonrpc":"2.0","id":"1","method":"tools/list"})) else {
            panic!()
        };
        assert_eq!(v["result"]["tools"][0]["annotations"]["readOnlyHint"], true);
        let Action::Reply(v) =
            rpc(&json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"delete"}}))
        else {
            panic!()
        };
        assert_eq!(v["error"]["code"], -32602);
        assert!(matches!(
            rpc(&json!({"jsonrpc":"2.0","method":"notifications/initialized"})),
            Action::Accepted
        ));
    }
}

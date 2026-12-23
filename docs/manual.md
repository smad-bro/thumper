# Optional terminal setup

For a standalone Worker without the dashboard or D1, you need a macOS or Linux computer, [Rust stable](https://rustup.rs/), a personal Google account linked in the Google Health mobile app, and a Cloudflare account with a workers.dev subdomain. The Rust setup client uses Unix file permissions. All application logic is Rust. Cloudflare's Rust build tool generates the JavaScript adapter for WebAssembly.

## 1. Configure your Google account

1. Create a dedicated [Google Cloud project](https://console.cloud.google.com/projectcreate) and enable [Google Health API](https://console.cloud.google.com/apis/library/health.googleapis.com).
2. In Google Auth Platform configure an **External** audience in **Testing** and add your personal Google account as a test user. Supply your own app and contact details.
3. In Data Access add only the following scopes. Create a **Desktop app** OAuth client and download its JSON into a private directory outside your checkout.

```text
https://www.googleapis.com/auth/googlehealth.activity_and_fitness.readonly
https://www.googleapis.com/auth/googlehealth.sleep.readonly
https://www.googleapis.com/auth/googlehealth.health_metrics_and_measurements.readonly
```

Google's [setup guide](https://developers.google.com/health/setup) explains testing limitations. **Testing refresh tokens expire after seven days.** To reconnect, repeat the local authorization into a fresh output file and use `update` below. Review [Google verification](https://developers.google.com/health/app-verification) before broader distribution. Never share your OAuth client or run this single-owner Worker as a shared login service.

## 2. Build and authorize locally

**Do not use this deployment command to update a browser installation.** It replaces the dashboard bindings and all keys. Run in the repository root. Replace the private directory with your own path, and name your downloaded JSON `client.json` there. Keep that directory outside all Git checkouts.

```sh
umask 077
private=/absolute/path/to/private-directory
rustup target add wasm32-unknown-unknown
cargo install worker-build --version 0.9.0 --locked
cargo build --release --locked --manifest-path setup/Cargo.toml
setup=./setup/target/release/thumper-setup
"$setup" key "$private/agent.key" > "$private/digests.txt"
"$setup" connect "$private/client.json" "$private/grant.json"
worker-build --release
```

Open the local URL shown in your terminal. Review the disclosure, sign in to your own Google account and approve the read-only categories you need. The local listener accepts the Google callback on a temporary loopback port, checks OAuth state, uses PKCE and verifies Google Health identity. The setup client saves credentials in an owner-only file. It refuses to overwrite an existing key or grant. If you have set `CARGO_TARGET_DIR`, adjust the setup binary path.

## 3. Deploy to Cloudflare

Create an account-scoped [Cloudflare API token](https://developers.cloudflare.com/fundamentals/api/get-started/create-token/) with Workers Scripts Write access. Load it into `CLOUDFLARE_API_TOKEN` using your secret manager. Set `CLOUDFLARE_ACCOUNT_ID` to your account ID. Keep tokens out of commands and shell history. Choose a new Worker name and the local UTC offset in minutes. The example uses UTC.

```sh
"$setup" deploy "$CLOUDFLARE_ACCOUNT_ID" thumper 0 "$private/grant.json" "$private/digests.txt"
unset CLOUDFLARE_API_TOKEN
```

The deployment command sends the generated Worker modules, rate limiter, fixed UTC offset, agent key digests and Google secrets to Cloudflare. It enables the workers.dev endpoint and disables preview routes. If updating an existing dedicated Thumper instance, replace `deploy` with `update`. This replaces the code and all bindings, including the authorized key list. Use a unique rate-limit namespace in `worker.json` for each instance in the same account.

## 4. Verify and connect

Get the exact HTTPS URL from your Workers dashboard. Check that unauthenticated access returns 401. Avoid including the key in a URL, source file, prompt or command-line argument.

```sh
base=https://YOUR-WORKER.YOUR-SUBDOMAIN.workers.dev
curl -i "$base/healthz"
printf 'Authorization: Bearer %s\n' "$(cat "$private/agent.key")" | curl -fsS --header @- "$base/healthz"
```

**MCP** — Configure a Streamable HTTP client at `/mcp` with the agent key in its protected bearer-token field. Supported protocol versions include 2025-03-26, 2025-06-18 and 2025-11-25. Use a client capable of supplying custom authentication headers. There is no public OAuth discovery endpoint, browser CORS grant, or persistent SSE stream.

**REST** — For a custom connector such as Muse, use the authenticated `/openapi.json` description if the client supports it, or define a read-only `GET /v1/summary` tool. Store the agent key in the connector's secret store. Every request requires `Authorization: Bearer <key>`. An agent with a key can read all enabled categories across date ranges. Only grant access if you consent to that service processing the results.

Example MCP tool arguments for a weekly sleep report

```json
{"name":"get_health","arguments":{"metric":"sleep","days":7}}
```

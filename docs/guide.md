# Thumper guide

[Browser setup](../README.md#1-deploy-to-cloudflare) · [Agent permissions](#agent-permissions) · [Reports](#reports) · [Troubleshooting](#troubleshooting) · [API](#api) · [Development](#development)

## Open an agent

Go to **Agents → Add agent**. Expand **Access for this key** to choose permissions or give the agent a custom name. Click **Open** once. Keep the Thumper tab open for your key.

![Thumper app chooser with web apps, desktop apps and manual MCP and REST setup](agents.png)

| App | What opens | What you do |
| --- | --- | --- |
| [Muse](https://muse.ai/) | Muse with a setup message on your clipboard | Check that the message begins with “Create a read-only custom connector” before sending. Enter the key only through the secure Connect form. |
| [Claude](https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp) | Claude’s Connectors page | Add a custom web connector named Thumper. Paste the copied MCP URL. Select API key, then Authorization: Bearer. Paste just the key. |
| [Mistral Vibe](https://docs.mistral.ai/vibe/work/web/connectors/mcp-connectors) | Vibe with the MCP URL on your clipboard | Open Connectors from the sidebar, choose Add Connector → Custom MCP Connector and enter Thumper and the URL. Select Connect, then HTTP Bearer Token. |
| [VS Code](https://code.visualstudio.com/api/extension-guides/ai/mcp) | An MCP installation prompt | Review the server URL. Install and start Thumper, then enter the key in the password prompt. |
| [Cursor](https://cursor.com/docs/context/mcp/install-links) or [LM Studio](https://lmstudio.ai/docs/app/mcp/deeplink) | The app’s MCP installer with the URL and an empty credential placeholder | Edit the Thumper entry in personal MCP settings. Replace `<THUMPER_API_KEY>`, including the angle brackets, leaving `Bearer ` before the key. Save and enable the server. |

Desktop shortcuts need the corresponding app installed. Cursor and LM Studio may save the key as plain text in `mcp.json`. Keep it out of project files, shared settings and source control. Use a personal connector for health data.

If the browser blocks a popup or clipboard access, use the link or manual instructions on the key page. For an existing key, open **Agents → your agent → Connection setup**. This reopens setup without issuing another key. App availability and custom connector permissions depend on your account.

## Agent permissions

For a new connection, open **Agents → Add agent → Access for this key**. Each key starts with daily readings for all three health categories. Use a separate key for each agent. After connecting, check **Last used** under **Agents** to confirm the first successful request.

For an existing connection, open **Agents**, choose the agent and select **Save access** after editing. The next request uses the new permissions. If the tool list looks outdated, refresh it. For Muse, use **Refresh Muse tools** on the agent page.

| Permission | What the agent can read |
| --- | --- |
| About me | Your preferred name, routine and time offset |
| Goals | The goals you entered in your profile |
| Body details | Your age, height and weight, if provided |
| Daily readings | Current and historical data for the selected categories |
| Baseline & changes | Yesterday’s values and comparisons with the previous 28 days, even if daily readings are off |

**Example** — To ask “How did my sleep compare with a typical night?”, enable **Sleep** and **Baseline & changes**. Clear **Activity** and **Heart & vitals**. To share a bedtime goal too, save it under **Profile** and enable **Goals** for that agent.

![Sample Muse permissions for sleep, comparisons, goals and profile information](access.png)

Shared profile fields and relevant comparisons travel with health responses automatically. The agent decides when to call a tool. Agents with daily history can calculate their own averages. Removing access stops future requests for that data. An agent may keep earlier results.

### How comparisons work

Thumper calculates a median for steps, main sleep duration by local wake date, resting heart rate and heart rate variability (RMSSD). Each metric needs at least seven distinct days of data in the preceding 28 days. Missing or conflicting values are excluded. A reported zero counts. Without enough history, the median and change are unknown.

To stop all access for an agent, choose **Revoke key**. This also deletes its usage totals. For full removal, see [Privacy and deletion](../PRIVACY.md#stop-sharing-or-remove-data).

## Reports

**Usage** shows 7 or 30 days of requests. Select an agent to filter the chart. Expand a tool for the last request, errors, partial results and MCP or REST counts. **Download CSV** exports daily totals for the current selection.

![Sample seven-day report with 65 requests grouped by agent and tool](reports.png)

One authenticated API request counts once, even if it covers multiple metrics. Tool discovery counts as a connection check. Completed requests can return no records. A partial result means some requested data was unavailable. The average time measures Worker processing, excluding report updates and the network trip to the client.

Totals start when reporting is deployed. They exclude failed authentication and expire after 30 calendar days. The approximate last successful use of an active key remains visible until you revoke it.

**Data updates** shows the last Google verification, profile edit, agent request and time wearable data was returned to agents. **Check now** queries the last seven days for each metric. Only you see those results. A record date can differ from the tracker’s sync time.

## Troubleshooting

### Cloudflare didn’t ask for a password

Open your Worker’s **Settings** and add `SETUP_PASSWORD` as a secret, then deploy again. Use a dedicated D1 database, keep preview builds off and keep the detected commands `npm run build` and `npm run deploy`. Changing the original password makes existing settings unreadable. [Cloudflare deployment guide](https://developers.cloudflare.com/workers/platform/deploy-buttons/)

### Google won’t connect

- **Wrong account** — Sign in to the Google Health mobile app with a personal Google account. Add that address in [Audience](https://console.cloud.google.com/auth/audience) as a test user.
- **Missing permissions** — Enable the [Google Health API](https://console.cloud.google.com/apis/library/health.googleapis.com) in the same project as your OAuth client. In [Data Access](https://console.cloud.google.com/auth/scopes), add the three read-only scopes from Thumper.
- **No JSON file** — Paste the client ID and secret directly into your own Thumper dashboard. Never give them to an agent.
- **Redirect mismatch** — In [Clients](https://console.cloud.google.com/auth/clients), edit your **Web application**. Copy the entire HTTPS address ending in `/oauth/callback` from Thumper into **Authorized redirect URIs**. Use the same host throughout setup. [Google’s redirect requirements](https://developers.google.com/identity/protocols/oauth2/web-server#uri-validation)
- **Expired page** — Reopen your Worker and restart the connection. Dashboard sessions last 30 minutes. A pending Google authorization lasts 10 minutes.
- **Expired access** — Open **Health → Renew Google Health** and use the same account. [Testing access lasts seven days](https://developers.google.com/health/setup#token_behavior_during_testing). Review [Google’s verification guide](https://developers.google.com/health/app-verification) before changing the publishing status.

**Test connection** checks the Google Health identity without requesting measurements. To switch accounts, disconnect first. Disconnecting removes the profile, keys and usage totals. To replace only the web client, save it under **Health** for the next renewal.

### Signing in again

To use Google next time, sign in with your setup password and choose **Health → Dashboard sign-in → Enable Google sign-in**. Link only your own account. This separate permission uses your identity and email. Keep your original password for recovery. Turning off Google sign-in ends all dashboard sessions and leaves agent keys active.

### The agent can’t connect

- **Lost key or 401** — A bearer token field takes the key alone, starting with `thp_`. If you lost it, add a replacement agent, test the new key and revoke the old one.
- **Muse already shows Connect** — Skip the setup message. Enter the key only in the secure credential form. If there’s no secure form, stop.
- **Muse shows 403** — Open **Agents → Muse → Connection setup → Troubleshoot a 401 or 403**. Copy the retry message. For [Cloudflare error 1010](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-1xxx-errors/error-1010/), use a descriptive User-Agent such as `Thumper-Muse/1.0`. For `origin_denied`, confirm you created a **Muse** key and the client is using its actual origin.
- **No tools** — Check the agent’s permissions, then refresh tool discovery. A client that supports only OAuth cannot use Thumper’s bearer key directly.

Keep keys, headers, client credentials and callback URLs containing codes out of messages and support requests.

## API

Use the HTTPS URL of your own Worker. Put the key in the client’s secure bearer field or use a protected `Authorization: Bearer <key>` header. Never put the key in a URL.

For MCP, choose **Streamable HTTP** and use `POST /mcp`. For REST, authenticated `GET /openapi.json` lists the routes available to the key. Tool discovery returns descriptions without reading health or profile data.

| MCP tool | REST example | Result |
| --- | --- | --- |
| `get_health` | `GET /v1/summary?days=7` | Selected daily readings |
| `get_profile` | `GET /v1/profile` | Shared profile fields, without contacting Google |
| `get_baseline` | `GET /v1/baseline` | Personal medians, units and days observed |
| `get_insights` | `GET /v1/insights` | Yesterday’s values and changes from those medians |

For `get_health`, provide a `metric` and optionally `days` and `until`. For REST, use `GET /v1/{metric}` with the same optional query parameters. The three other tools and routes take no arguments.

- `days` accepts 1–30. The default is one day, or seven for `trends`.
- `until` is the inclusive last date in `YYYY-MM-DD`, defaulting to today. Update **Health → Time offset** when your local UTC offset changes. The `today` alias accepts only today.
- Grouped metrics include only permitted signals. Shared profile fields appear in `context`. For supported signals, `baseline` uses the earlier of yesterday and the requested end date as the comparison day.

| Metric | Data |
| --- | --- |
| `today`, `summary`, `trends` | Steps, sleep, resting heart rate and nightly HRV |
| `sleep` | Session times, main sleep flag when available, minutes asleep and awake, stage totals |
| `activity`, `steps`, `distance`, `workouts` | Combined or individual activity signals, distance in millimeters |
| `heart-rate`, `resting-heart-rate` | Daily minimum, maximum and mean or daily resting BPM |
| `hrv`, `oxygen`, `respiration` | RMSSD in milliseconds, mean oxygen percentage, breaths per minute |
| `recovery` | Sleep, resting heart rate, HRV, oxygen and breathing rate |

Thumper reads [wearable sources](https://developers.google.com/health/filters) on demand. Results may include multiple devices. Thumper provides observations without a composite score or medical interpretation.

Check `errors` for partial results. Empty arrays can mean a sync is pending. Shorten the range for `narrow_date_range`, reconnect for `reconnect_google`, check API access and scopes for `scope_or_api_denied` and back off for HTTP 429.

## Development

The Worker, dashboard and browser interactions use Rust. CSS styles the views. The build generates WebAssembly and JavaScript bindings. Cloudflare builds on x86-64 Linux. For a local check with Rust and npm, run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown
cargo install worker-build --locked --version 0.9.0
cargo test --locked
cargo test --locked --manifest-path setup/Cargo.toml
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
worker-build --release
npm ci
npm run deploy -- --dry-run
```

The [optional terminal setup](manual.md) creates a separate API-only deployment. It replaces Worker bindings. Never run it over a dashboard installation.

The sign-in button uses [Google’s official branding asset](https://developers.google.com/identity/branding-guidelines). Google retains its rights in that asset and its trademarks.

## App icons

The dashboard serves these files locally. Product names and marks belong to their owners. The MIT license covers Thumper’s code and grants no rights to third-party marks.

[Meta Muse app icon](https://muse.ai/images/landing/brand/muse-app-icon.svg) · [Claude icon](https://claude.com/icon.svg) · [Mistral brand mark](https://mistral.ai/brand/) · [VS Code brand kit](https://code.visualstudio.com/brand) · [Cursor icon](https://cursor.com/marketing-static/favicon.svg) · [LM Studio icon](https://lmstudio.ai/assets/marketing/logo-192x192.png) · [MCP site icon](https://modelcontextprotocol.io/)

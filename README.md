# Thumper

Give your own agents read-only access to synced Fitbit and Pixel Watch data. Each person runs a private Worker in their own Cloudflare account. The code is public under the [MIT license](LICENSE).

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/smad-bro/thumper)

**Set up in a browser.** You need a GitHub account, Cloudflare Workers, and a personal Google account already linked to Google Health. You can do this from a phone or computer. Cloudflare builds the Rust app for you.

## Get connected

1. **Deploy.** Click the button above. Connect GitHub, choose a fresh Worker and D1 database, and let Cloudflare create your copy. Choose a private copy and turn off preview builds to keep the deployment isolated. Generate a unique random password of at least 32 characters in your password manager. Save it as the **SETUP_PASSWORD** secret in Cloudflare. Keep it safe. It unlocks your dashboard and encrypts your connection settings.
2. **Open your Worker.** After the build, visit your own HTTPS Worker URL and enter that password. Choose **Set up Google Health**. The wizard links to the Google Cloud pages and supplies the exact scopes and redirect URI.
3. **Authorize Google.** Use a dedicated Google Cloud project, enable Google Health API, select an External audience in Testing, and add yourself as a test user. Create a **Web application** OAuth client with the redirect URI from Thumper. Select the downloaded client JSON in the dashboard to fill both fields, or paste the ID and secret. Review the time offset and select **Continue to Google**.
4. **Pick your agent.** Review **Choose access for this key** before selecting an agent. Choosing an agent creates a key and shows it once. Follow the short guide on that page. Return to **Agents** to check the last request or revoke a key.

Each deployment needs its own Google OAuth client. Google controls consent. In [Testing mode](https://developers.google.com/health/setup), reconnect every seven days under **Health → Reconnect Google Health**. Use [Google’s verification guide](https://developers.google.com/health/app-verification) before changing your audience. The app serves a single owner. You can save a replacement web client in Google Health before renewal without interrupting your current grant.

![Example Thumper dashboard with two used keys and one waiting for a request](docs/dashboard.png)

*Example deployment with synthetic connections.* Solid lines represent keys used for MCP or REST. Dashed lines are waiting for a first request. A request timestamp shows when the key was last used. **Test connection** checks your Google Health identity without fetching measurements.

## Sign in faster next time

Open **Health → Enable Google sign-in** while signed in with the setup password. Select your own Google account. Only that account can use the Google button, and the original password stays available for recovery. Dashboard sign-in requests identity and email separately from wearable access. Turning off Google sign-in signs out all dashboard sessions and leaves agent keys active.

## Set up your profile once

1. Open **Profile**. Enter a preferred name, routine and goals. Age, height and weight are optional. The time offset comes from **Health**.
2. Under **Agent access**, expand a key. Select **About me** for name, routine and time offset. **Goals** and **Body details** have separate checkboxes.
3. Choose **Daily readings**, **Baseline & changes**, or both. Limit either choice to **Sleep**, **Activity** or **Heart & vitals**. Save changes. Clearing both health choices stops wearable access. Clearing every permission leaves an inactive key you can re-enable.
4. Ask your agent a question such as “How did my sleep compare with my usual night?” Thumper includes the permitted profile fields and relevant personal baselines in health responses. If the agent caches its tool list, refresh discovery. After saving, Muse owners can copy **Refresh Muse tools** into their existing chat. The message contains no profile or key.

Each key has its own permissions. Existing keys keep their daily readings. New keys also start with all daily categories checked. **Choose access for this key** lets you change that before creation. Profile sharing and comparisons are off by default. An agent with daily history can calculate its own averages. To share only Thumper’s comparisons, clear **Daily readings** and select **Baseline & changes**. This includes yesterday’s individual values for the selected metrics.

Thumper sends nothing on a schedule. Tool discovery returns descriptions only. A client decides when to call tools and how to use their results. Share only what you trust it to receive. Removing a permission affects subsequent requests and cannot erase earlier responses.

### What counts as usual?

Thumper compares yesterday in your configured time offset with the preceding 28 days. It calculates a separate median for daily steps, main sleep minutes by local wake date, resting heart rate and HRV (RMSSD). A metric needs seven distinct observed days. Missing and conflicting values are excluded. A reported zero counts. Insufficient history produces a null median and change. Thumper calculates these numbers on demand and discards the underlying history after the request.

## Connect an agent

- **Meta Muse** — Select **Copy setup & open Muse**. Paste the prepared request into Muse. The message contains the MCP address and setup instructions only. Return to Thumper for the key and enter it only in Muse’s secure credential form. If that form is unavailable, stop. [How Muse handles custom connectors](https://www.meta.com/en-gb/help/superintelligence/1687253048996149/).
- **VS Code** — Select **Install in VS Code**, review the server and confirm. Start Thumper and enter the key in the password prompt. The [install link](https://code.visualstudio.com/api/extension-guides/ai/mcp) carries a reference to the prompt. Your key stays out of the URL.
- **Other MCP clients** — Copy the MCP URL and select Streamable HTTP with bearer authentication. List the read-only tools shared with your key. The client must support protected bearer tokens or custom headers. OAuth-only agents need another connection method.
- **REST clients** — Copy the endpoint URL for a GET request. The authenticated `/openapi.json` lists the routes available to that key. Use a dedicated bearer field or a protected `Authorization` header with value `Bearer <key>`.

Daily access includes historical date ranges for the selected categories. Only connect an agent you trust to process that data. Never paste secrets into a chat or repository. The Worker fetches [Google and Fitbit wearable sources](https://developers.google.com/health/filters) on demand. They can include several trackers and reflect the latest sync. No health observations are stored in D1.

## What you get

| Request | Returned observations |
| --- | --- |
| `GET /v1/summary?days=7` | Steps, sleep sessions, resting heart rate and HRV |
| `GET /v1/activity` | Steps, distance and workouts |
| `GET /v1/recovery` | Sleep, resting heart rate, HRV, oxygen saturation and respiratory rate |
| `GET /v1/trends?days=30` | Dated observations for comparisons |
| `GET /v1/profile` | Shared fields only, without contacting Google |
| `GET /v1/baseline` | Personal medians, units and days observed |
| `GET /v1/insights` | Yesterday’s values and changes from those medians |
| `POST /mcp` | Authorized tools from `get_health`, `get_profile`, `get_baseline` and `get_insights` |

`get_health` accepts a metric and optional `days` and `until`. The other tools take no arguments. The three corresponding REST endpoints accept no query parameters. Grouped metrics include only shared signals. The Worker rejects requests for an unshared metric before contacting Google. Shared details appear under `context`. If comparisons are enabled, daily requests include `baseline` for supported signals, using the earlier of yesterday and the requested end date as the comparison day.

There is no composite recovery score or medical interpretation. An absent observation means no reported data. Check the response's `errors` object for partially unavailable signals.

## Setup help

- Keep Cloudflare’s detected build and deploy commands, `npm run build` and `npm run deploy`. If Cloudflare skips the password prompt, add **SETUP_PASSWORD** as a Worker secret in Settings and deploy again. Never put it in the repository. Use a separate D1 database per Worker.
- For a redirect mismatch, copy the complete HTTPS address from the wizard into **Authorized redirect URIs** on the Google Web client. The path is `/oauth/callback`. Use the same host throughout setup. Google may need several minutes to apply changes.
- Leave the setup tab open. The owner session lasts 30 minutes. A pending Google sign-in lasts 10 minutes. Reopen the dashboard if a session expires. To switch Google accounts, disconnect first. That erases the profile and revokes every key.
- If Muse reports **403** during discovery, expand its row in **Agents** and copy the retry message. [Cloudflare error 1010](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-1xxx-errors/error-1010/) means the request was blocked before reaching Thumper. Configure a descriptive User-Agent such as `Thumper-Muse/1.0`. For `origin_denied`, verify the service is using its actual origin and a Muse key. For **401**, use the 47-character key starting with `thp_` in Muse’s secure Connect form. Skip the setup message if the connector already exists. Do not add `Bearer` in a token field. A missing header, malformed key, repeated bearer prefix and revoked key return distinct codes. Never share raw request headers.
- To replace a lost agent key, issue another, update the agent, then revoke the old key. Changing the setup password makes stored settings unreadable. Keep a backup of the original password.
- The [optional terminal guide](docs/manual.md) covers the separate, API-only deployment. It replaces all Worker bindings. Do not run it over a dashboard deployment.

## API details

`GET /v1/{metric}` accepts an optional `days` integer from 1 through 30 and an inclusive `until` date in YYYY-MM-DD format. The default is one day ending today, except for `trends` which defaults to seven days. The `today` alias only accepts today. The deployment offset determines today's date. Change the offset after a time-zone or daylight-saving change. Google assigns civil dates to observations using the recorded offsets.

| Metric | Contents |
| --- | --- |
| `today`, `summary`, `trends` | Steps, sleep, daily resting pulse and nightly HRV |
| `sleep` | Session start and end, main sleep flag when available, minutes asleep and awake, stage totals |
| `activity`, `steps`, `distance`, `workouts` | Combined or individual activity signals. Distance is in millimeters |
| `heart-rate`, `resting-heart-rate` | Daily min, max and mean or daily resting BPM |
| `hrv`, `oxygen`, `respiration` | RMSSD in milliseconds, mean oxygen percentage, breaths per minute |
| `recovery` | A group of five observations, listed above |

A query can span multiple pages. Thumper limits page count, response size, request duration and parallelism. Split the range if you receive `narrow_date_range`. An upstream failure can produce partial results with per-signal errors. If every signal fails, expect a non-2xx response. Reconnect for `reconnect_google`, check the scopes for `scope_or_api_denied`, and back off for 429. Empty arrays can mean a sync is pending.

## Development

The Worker, HTML views, OAuth, MCP, REST and browser interactions use Rust. CSS styles the views. The build generates WebAssembly and its JavaScript bindings. npm runs the pinned build tools. The hosted build targets x86-64 Linux. For local development with a Rust toolchain, run the following in the repository root.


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

[Privacy and data handling](PRIVACY.md) · [Security and key rotation](SECURITY.md) · [MIT license](LICENSE)

The sign-in button uses [Google’s official branding asset](https://developers.google.com/identity/branding-guidelines). Google retains its rights in that asset and its trademarks.

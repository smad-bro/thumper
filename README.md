# Thumper

Ask Muse, Claude or another AI agent about your Fitbit or Pixel Watch data. Thumper runs in your Cloudflare account. You control what each agent can read.

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/smad-bro/thumper)

[Setup](#1-deploy-to-cloudflare) · [Agent permissions](docs/guide.md#agent-permissions) · [Reports](docs/guide.md#reports) · [Troubleshooting](docs/guide.md#troubleshooting)

![Thumper dashboard with sample data showing two active agents and one waiting for its first request](docs/dashboard.png)

## 1. Deploy to Cloudflare

**No installation needed.** Use a browser, GitHub, Cloudflare and the personal Google account linked to Google Health.

1. Click [Deploy to Cloudflare](https://deploy.workers.cloudflare.com/?url=https://github.com/smad-bro/thumper). Connect GitHub, choose a private copy and create a new D1 database for `THUMPER_DB`.
2. Generate a random password of 32+ characters in your password manager. Use it for the `SETUP_PASSWORD` secret. Changing it makes saved settings unreadable.
3. Deploy with the defaults. Open your new `workers.dev` URL and enter that password.

## 2. Connect Google Health

Select **Set up Google Health**. Keep Thumper open for the Google Cloud links.

1. Create a Google Cloud project and enable **Google Health API**.
2. In **Google Auth Platform**, enter your app details. Choose **External**, keep **Testing** and add yourself as a test user under **Audience**.
3. In **Data Access**, add the three read-only scopes shown in Thumper.
4. In **Clients**, create a **Web application**. Copy Thumper’s exact **Authorized redirect URI** into Google and download the client JSON.
5. Import the JSON in Thumper, check your time offset and select **Continue to Google**. Approve access.

In [Google’s Testing mode](https://developers.google.com/health/setup#token_behavior_during_testing), reconnect every seven days under **Health → Renew Google Health**.

## 3. Connect your agent

Under **Access for this key**, review what to share. Daily readings and history are on by default. Profile sharing and comparisons are off.

Select **Open** beside your app. Return to Thumper to copy the **one-time key**. Never paste it into chat.

| Agent | Finish connecting |
| --- | --- |
| **Muse** | Review and send the copied setup message. Enter the key only in the secure **Connect** form. |
| **Claude** | Add a custom connector with the copied URL. Choose **API key** and **Authorization: Bearer**. |
| **Mistral Vibe** | In **Connectors**, add a custom MCP connector. Paste the URL and use the key as the bearer token. |
| **VS Code** | Install and start Thumper for GitHub Copilot. Enter the key in the password prompt. |
| **Cursor or LM Studio** | Review the installation. Replace `<THUMPER_API_KEY>` in your private MCP settings and keep the `Bearer ` prefix. |

For other agents, use **MCP** (Streamable HTTP) or **REST** (GET) with bearer authentication. [See the chooser and setup tips](docs/guide.md#open-an-agent).

To test MCP, ask **“List Thumper’s tools without reading my data.”** With daily readings enabled, look for `get_health`.

## After setup

- **Profile** — Save your routine and goals once.
- **Agents** — Add another agent, edit permissions, enable **Baseline & changes** or revoke a key.
- **Reports → Usage** — View 7 or 30 days of requests by agent and tool, or download a CSV.
- **Reports → Data updates → Check now** — See the latest readings and record dates. Device sync time is unavailable.

Thumper fetches readings on demand and doesn’t save them. Agents may keep what you share.

[MCP and REST API](docs/guide.md#api) · [Rust development checks](docs/guide.md#development) · [Privacy](PRIVACY.md) · [Security](SECURITY.md#per-key-permissions) · [MIT license](LICENSE)

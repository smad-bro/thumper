# Thumper

**Google Health for AI agents.** Ask Muse, ChatGPT Dots, Grok Bot or Claude Duet about your Fitbit or Pixel Watch. Thumper runs in your Cloudflare account and gives each connection only the read access you choose.

> How did I sleep last night compared with my usual week?

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/smad-bro/thumper)

[Setup](#1-deploy-to-cloudflare) · [Agent permissions](docs/guide.md#agent-permissions) · [Reports](docs/guide.md#reports) · [Troubleshooting](docs/guide.md#troubleshooting) · [Releases](https://github.com/smad-bro/thumper/releases)

![Sample overview showing recent access for Muse, ChatGPT & Dots, Grok Bot and Claude & Duet, with seven days of requests](docs/dashboard.png)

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

1. Open **Agents → Add agent**. Under **What this agent can read**, choose permissions. Daily readings and history are on by default. Profile and comparisons are off.
2. Choose an app. Thumper shows its instructions first. Use the button there to open the app when you’re ready.
3. Ask the app to **“List Thumper’s tools without reading any data.”** Return to Thumper and select **Test connection → Save agent**. Personal data stays private until you save.

| Agent | How to connect |
| --- | --- |
| Muse | Copy the setup message and open Muse. Put the one-time key in the secure **Connect** form. Never paste it into chat. |
| ChatGPT & Dots | Add a custom MCP server in Plugins and sign in with OAuth. |
| Grok Bot | Add a custom MCP connector under Connect apps and choose OAuth. |
| Claude & Duet | Add a custom web connector and choose automatic registration. |
| Codex, Gemini, Hermes Agent, OpenBot | Sign in with OAuth. No API key needed. |
| Mistral Vibe, VS Code, Cursor, LM Studio | Follow the app’s instructions for using a key. |

Dots and Duet can share their parent app’s permissions and usage report where supported. [See all setup instructions, screenshots and manual MCP or REST options](docs/guide.md#open-an-agent).

## After setup

- **Overview** — See which agents received readings, which only checked the connection and what needs attention.
- **Profile** — Save your routine and goals once.
- **Agents** — Add another agent, edit permissions, enable **Baseline & changes** or revoke access.
- **Reports → Usage** — View 7 or 30 days of requests by agent and tool, or download a CSV.
- **Reports → Data updates → Check now** — See the latest readings and record dates. Device sync time is unavailable.

Thumper fetches readings on demand and doesn’t save them. Agents may keep what you share.

[MCP and REST API](docs/guide.md#api) · [Rust development checks](docs/guide.md#development) · [Privacy](PRIVACY.md) · [Security](SECURITY.md#per-key-permissions) · [MIT license](LICENSE)

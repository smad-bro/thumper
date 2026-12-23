# Privacy and deletion

Thumper is self-hosted software. Its maintainers do not operate a shared backend and receive no health records from an independent installation. The operator controls the Worker, its credentials and any connected agents.

Thumper's use of information received from Google Health API adheres to the [Google Health API Developer and User Data Policy](https://developers.google.com/health/policies/health-api-developer-user-data-policy), including the Limited Use requirements.

## What happens when you connect

The dashboard requests read-only access to wearable activity, sleep and health measurements. The optional JSON importer reads your Google web client file in the browser. Submitting the form sends the ID and secret to your own Worker. Google handles consent. Thumper verifies the linked Google Health identity and keeps its digest so reconnecting cannot silently transfer existing keys to a different account.

The Worker keeps Google credentials, permissions, identity digest, connection metadata, time offset, agent labels, connection permissions, optional profile details and goals, and key digests in an encrypted configuration in your D1 database. It also stores temporary encrypted OAuth state, expiring session references and approximate last-request times by connection ID. The owner session uses a secure HTTP-only cookie. Keys appear once when created. The separate terminal installation stores credentials locally and in Worker secrets.

Enabling Google sign-in links one owner to the dashboard. That separate sign-in requests OpenID identity and email from Google. Thumper uses Google’s user information endpoint and saves a digest of the account identifier. The sign-in flow uses a short-lived secure cookie. It does not save a sign-in refresh token. Some operators configure their own verified Gmail address as a private Worker secret for the first login.

Choosing an agent opens a local guide. Thumper stores unfinished setups separately in the encrypted configuration. Each expires after 30 minutes. Expired setups stop working and are removed on the next configuration write. **Cancel setup** removes a draft immediately. Until you select **Save agent**, a draft allows only connection checks and discovery. Thumper stores whether the test succeeded and excludes these requests from usage reports.

Thumper loads logos locally. The launch button on the guide opens the selected site or installed app. Depending on the app it copies the server URL, copies setup instructions, opens an unsent draft or passes public configuration to an installer. Your Worker address and connection ID may appear in your clipboard, browser history or the receiving app. Launch links exclude health data, profile details and tokens.

**Sign in with Thumper** creates a pending connection. Only owner approval can grant access. Thumper stores the connection ID, permissions, expiration times, hashed client and token identifiers, and temporary authorization details in the encrypted configuration. A secure cookie may retain a pending request for five minutes during sign-in. Expired grants stop working. Remove the connection in Agents to delete the record. The agent receives its own access and refresh tokens.

A plugin can be shared across products. [Dots](https://help.openai.com/en/articles/20001529-dots-privacy-security-and-safety-faqs) can use ChatGPT plugins. [Claude Duet](https://support.claude.com/en/articles/11176164-use-connectors-to-extend-claude-s-capabilities) can use supported Claude web connectors. Thumper reports usage per connection and cannot tell which surface used shared credentials. Check access in the app before authorizing health data.

**API key apps** show the key once in Thumper. The setup message and app launcher never include the key. Clipboard managers may retain it. Cursor and LM Studio may store it in plain text in personal settings. Never use a shared workspace for a private health connection.

## Your profile and agent access

You control each connection under **Agents → your agent → Access**. About me shares your name, routine and time offset. Goals and body details are independent. Selections apply to future edits too. Clear a field and save to delete it from the active profile. Edits affect subsequent requests. No personal text is sent in setup messages or tool discovery.

Daily readings include selected historical records. Baseline and changes use up to 28 preceding days to compute medians and can expose yesterday’s values even when daily readings are off. Agents with both permissions get relevant baselines automatically in daily responses. Shared profile fields travel with reports and can be requested independently. An agent can retain and combine results over time. Keep secrets out of your profile.

## What happens when you ask a question

Google supplies the requested records. Cloudflare processes them in the Worker and returns the selected measurements to the requesting client. The application creates no database of observations, sets no-store response headers, and does not write readings to logs. Infrastructure providers may process operational metadata according to their own policies. Agent services can store what they receive under their own retention rules.

Do not share an agent key until you have reviewed the recipient's policies and consented to the specific health feature. Avoid sending data to services that use it for advertising, resale or generalized model training. Each operator is responsible for their own notices and compliance.

## Owner-only reports

D1 stores daily usage totals by connection ID and operation group for 30 calendar days. Each row records counts, transport, outcome totals, cumulative processing time and the last request and data-return times. The key ID is a digest prefix. These counters are separate from the encrypted vault. Thumper excludes values, messages, profile text, query arguments, tokens and IP addresses from reports. Usage metadata can still reveal when a key was active. Reports and CSV require owner sign-in.

The Worker prunes expired rows on activity and hourly via a Cloudflare Cron Trigger, including when the dashboard is idle. Cleanup never contacts Google. The approximate last successful use of each active key remains available outside the reporting window. Removing the key also removes its totals. The profile and access settings keep their latest save timestamps.

Checking **Latest readings** requests recent data from Google for the owner. The Worker returns the newest available value and record date for each metric on that page. It does not save readings, grant new access, or send them to an agent.

## Stop sharing or remove data

Revoke access or the key in **Agents** and remove the connector. To stop all access, disconnect under **Google Health** and revoke Thumper in [Google account connections](https://myaccount.google.com/connections). Disconnect removes the active grant, profile, goals, agent grants, keys and usage totals from the dashboard. For complete removal, delete the Worker, D1 database, unused OAuth clients, imports, old deployment secrets, private files and backups. Providers may retain historical backups under their retention policies. Contact any agent service to remove retained conversations or results. These steps leave original records in Google Health unchanged.

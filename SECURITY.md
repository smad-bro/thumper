# Security

Use a dedicated deployment for one Google account. Dashboard connections can read only their approved categories and profile fields. The standalone terminal deployment gives every key access to all supported readings. The endpoint is reachable over the Internet and protected by bearer authentication. Do not deploy a public, unauthenticated proxy or let other people use your instance.

## Dashboard deployments

Use a fresh Worker, a dedicated D1 database and a unique random SETUP_PASSWORD of 32 or more characters. Back up the secret in a password manager. The app derives a key from that high-entropy secret with SHA-256 and seals configuration with AES-256-GCM. Short human-generated passwords are unsafe against offline guessing. The encrypted store protects a database copy in isolation. An administrator who controls the Worker or its builds can access credentials. Protect GitHub and Cloudflare, review changes before deployment and disable untrusted previews.

Keep the original secret for existing data. To recover from exposure, disable the Worker route, revoke the grant in Google, rotate Google credentials, and start with a fresh database, secret and agent keys. Restoring old database snapshots or Worker versions can restore revoked access. Delete obsolete credentials after migration.

- Limit each deployment to one owner. Use HTTPS. Login sessions expire after 30 minutes and are invalidated at sign-out. Owner forms check the origin, a session-bound CSRF value and the configuration revision. Google OAuth uses PKCE and a single-use state bound to the session.
- Google dashboard sign-in is optional. To link it, use the setup password, select Enable Google sign-in and choose only your own account. The Worker binds a digest of the Google subject. A new Google account cannot claim the dashboard. To turn it off, open Google Health settings. This invalidates existing sessions. Disconnecting Google Health also removes the sign-in binding.
- An operator provisioning a known personal Gmail owner can set the optional **OWNER_EMAIL** Worker secret before first sign-in. Use only your own exact Gmail address. The first login must have that Google-verified address, then the account identifier is pinned. Changing the secret cannot replace the pinned identity. Remove the secret if ownership changes. Never place an owner address in source control.
- Use one key per agent. Issue replacements in **Add agent**, then revoke the old key in **Agents**. The limit is 32 connections including unfinished setups. An agent key is independent of the owner cookie. Browser sign-in cannot authenticate MCP or REST.
- The application retains key digests and approximate usage timestamps. Access tokens and observations are processed on demand. Leave request logging and tracing off. Keep client JSON, setup secrets, cookies, keys, callback URLs with codes and screenshots of credentials private.

## Optional terminal deployment

- Generate one independent key per trusted agent. `thumper-setup key /private/new.key` prints only the SHA-256 digest. Append that digest on its own line in your private digests file. Up to 32 digests are accepted.
- To revoke a key, remove its line and redeploy with `update`. To disable all access quickly, disable the Worker route and revoke the app in [Google connections](https://myaccount.google.com/connections).
- If a Google grant leaks, revoke it at Google, reauthorize locally and update the Worker. Remove old copies and check deployment history before rolling back. Revoke a deployment API token after use.
- Protect downloaded JSON, grant files, agent keys and any backups with an OS secret manager or equivalent controls. Keep these files outside the repository. Do not enable request logging or tracing that could capture credentials, dates or responses.

## Verify before saving

A new dashboard connection stays separate from saved agents for up to 30 minutes. The Worker accepts MCP setup messages and tool discovery, or authenticated REST checks at `/healthz` and `/openapi.json`. It blocks data requests even after a successful check. Only successful tool listing or a REST check records verification for that specific draft. A new OAuth authorization resets its verification. This demonstrates that a client holds the credential, without proving the identity of the application.

Only the signed-in owner can save a verified connection. Save and cancel require the session’s CSRF token and use a conditional write against the latest encrypted configuration. Canceling, expiring or disconnecting invalidates unfinished setups. Previously saved agents keep their existing grants.

## Agent OAuth

The dashboard Worker supports [MCP authorization](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization) on a dedicated `/mcp/{id}` URL per connection. The URL and discovery metadata are public. Neither authenticates a request. OAuth tokens work only on their assigned MCP URL. Existing key clients keep using `/mcp` or REST.

- Registration is stateless. The Worker seals each registration for this origin and limits callbacks to known routes. It never fetches client-supplied URLs. Per-connection discovery binds the resource at registration. Root registrations must send the resource when requesting a code.
- Only the signed-in owner can approve. The five-minute review is bound to the session and configuration revision. Verify the app and callback before approving. A registered name or local callback alone cannot prove which app initiated the flow.
- Authorization uses S256 PKCE. A code is valid once for 90 seconds. Access tokens expire within an hour. The refresh token rotates on each exchange and expires 30 days after initial exchange. D1 conditional writes prevent two exchanges from consuming the same credential. The Worker keeps digests of these opaque credentials in the encrypted vault.
- Reauthorizing replaces the previous token pair on successful exchange. Revoke access in **Agents** to delete the connection, including pending codes. Removing the app in another product may leave a grant in Thumper. Revoke on both sides.
- Shared connections give each participating surface the same access. Use minimal permissions and check plugin availability in your account. Google Health tokens never go to agents.

## Boundaries

The Worker stores only digests of agent keys. It validates requests before calling Google, restricts upstream hosts and data types, and discards provider error details, identifiers, device IDs, workout notes and location fields.

A hosted connector may forward its exact origin on a query-free `POST /mcp`. Thumper accepts `https://muse.ai` with a Muse key, `https://claude.ai` with a Claude key and `https://chat.mistral.ai` with a Mistral Vibe key. For OAuth MCP paths, an explicit foreign origin must match the selected app’s web origin. Other foreign origins are rejected. No cross-origin dashboard or REST access is enabled. Server clients can omit Origin, so anyone holding a bearer key can use its permissions. Revoke exposed keys immediately.

App links contain no credentials. Review the Worker URL before pasting a key. Never commit a populated MCP configuration or sync it to shared storage.

The rate limiter permits approximately 30 authenticated calls per minute per Cloudflare location across the deployment. This is an abuse control, not an exact global quota. Each successful health query exchanges the refresh grant once and shares the resulting short-lived token among its subrequests. Use Google and Cloudflare limits when planning capacity. Separate deployments isolate owners.

## Per-key permissions

The Worker evaluates the authenticated connection on each request. It filters discovery, OpenAPI and Google requests and projects profile fields individually. Treat user-entered text as untrusted data. Agent instructions are guidance. Server checks enforce data access. Daily access allows computation of historical statistics. Comparison access includes yesterday’s value and cannot prevent a client from retaining earlier results.

Dashboard upgrades read older keys with their original daily access. Profile sharing and comparisons require explicit grants. After a save the encrypted document uses `scoped_agents` so older Workers that require `agents` cannot silently ignore restrictions. Use a permission-aware version when redeploying. The separate terminal installation has no owner profile or per-key settings.

## Owner-only activity reports

Reports, CSV and reading checks require an active owner session. Agent tokens never grant dashboard access. The latest readings action additionally requires same-origin POST, CSRF and a current configuration revision. Usage records contain only pseudonymous administrative aggregates. Operation names come from an allowlist. The counters omit rejected credentials and can miss requests if reporting storage fails or the configuration changes during a request. Use these as activity summaries, not a forensic audit trail.

The hourly cleanup runs against D1 only. Deploy the schedule from `wrangler.jsonc` with the dashboard. The optional standalone terminal installer has no D1 usage reports.

## Reporting

Use GitHub's private vulnerability reporting feature if available. Otherwise open a minimal issue asking the maintainer for a private contact. Exclude credentials, raw health data, private URLs and exploit details from public posts. Use synthetic data in tests and contributions.

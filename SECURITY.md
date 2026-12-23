# Security

Use a dedicated deployment for one Google account. Every configured key can read all supported observations for the connected account. The endpoint is reachable over the Internet and protected by bearer authentication. Do not deploy a public, unauthenticated proxy or let other people use your instance.

## Key management

- Generate one independent key per trusted agent. `thumper-setup key /private/new.key` prints only the SHA-256 digest. Append that digest on its own line in your private digests file. Up to 32 digests are accepted.
- To revoke a key, remove its line and redeploy with `update`. To disable all access quickly, disable the Worker route and revoke the app in [Google connections](https://myaccount.google.com/connections).
- If a Google grant leaks, revoke it at Google, reauthorize locally and update the Worker. Remove old copies and check deployment history before rolling back. Revoke a deployment API token after use.
- Protect downloaded JSON, grant files, agent keys and any backups with an OS secret manager or equivalent controls. Keep these files outside the repository. Do not enable request logging or tracing that could capture credentials, dates or responses.

## Boundaries

Google credentials stay in the operator's private setup files and encrypted Cloudflare secret bindings. The Worker only stores digests of the high-entropy agent keys. It validates requests before calling Google, restricts upstream hosts and data types, denies foreign browser origins, and discards provider error details, identifiers, device IDs, workout notes and location fields.

The rate limiter permits approximately 30 authenticated calls per minute per Cloudflare location across the deployment. This is an abuse control, not an exact global quota. Each successful health query exchanges the refresh grant once and shares the resulting short-lived token among its subrequests. Use Google and Cloudflare limits when planning capacity. Separate deployments isolate owners.

## Reporting

Use GitHub's private vulnerability reporting feature if available. Otherwise open a minimal issue asking the maintainer for a private contact. Exclude credentials, raw health data, private URLs and exploit details from public posts. Use synthetic data in tests and contributions.

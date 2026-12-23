# Privacy and deletion

Thumper is self-hosted software. Its maintainers do not operate a shared backend and receive no health records from an independent installation. The operator controls the Worker, its credentials and any connected agents.

Thumper's use of information received from Google Health API adheres to the [Google Health API Developer and User Data Policy](https://developers.google.com/health/policies/health-api-developer-user-data-policy), including the Limited Use requirements.

## What happens when you connect

The local setup client requests read-only access to wearable activity, sleep and health measurements. Google identifies your account and verifies that Google Health is linked. Thumper does not retain the identity response. Your computer receives the offline OAuth grant and a separate random key for each agent. Deployment sends the Google credentials and agent key digests to your Cloudflare account over HTTPS.

## What happens when you ask a question

Google supplies the requested records. Cloudflare processes them in the Worker and returns the selected measurements to the requesting client. The application creates no database of observations, sets no-store response headers, and does not write readings to logs. Infrastructure providers may process operational metadata according to their own policies. Agent services can store what they receive under their own retention rules.

Do not share an agent key until you have reviewed the recipient's policies and consented to the specific health feature. Avoid sending data to services that use it for advertising, resale or generalized model training. Each operator is responsible for their own notices and compliance.

## Stop sharing or remove data

Remove the connector and revoke its key, revoke Thumper in [Google account connections](https://myaccount.google.com/connections), delete the Worker and remove private files and backups. Contact any agent service to remove retained conversations or results. These steps leave original records in Google Health unchanged.

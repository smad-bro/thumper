# Contributing to Thumper

## Before you commit

Keep Google client files, OAuth grants, keys, local databases, exports and MCP configuration outside the checkout. Use synthetic readings and example domains in tests and screenshots. Check image metadata, open tabs, terminal paths and commit messages manually. A scanner cannot tell whether a reading is real.

Install [Gitleaks](https://github.com/gitleaks/gitleaks/releases) 8.30.1 or newer. From the repository root, review the staged changes and run the privacy check.

```sh
git diff --cached
scripts/check-privacy
```

To check every commit locally, install the script as a Git hook if you have no existing pre-commit hook or custom hooks directory.

```sh
hook=$(git rev-parse --git-path hooks/pre-commit)
test -e "$hook" || install -m 755 scripts/check-privacy "$hook"
```

If you already use a hook, add a call to `scripts/check-privacy` there. Run `scripts/check-privacy --history` before pushing to check all local refs. CI scans after you push. If a credential has already been shared, revoke or rotate it immediately and [report it privately](https://github.com/smad-bro/thumper/security/advisories/new). Include only the commit and file or workflow run in the report. Removing a file from the latest commit leaves earlier versions in history. Follow the [recovery steps](SECURITY.md) for your deployment.

## Verify your change

Follow the [development checks](docs/guide.md#development) for the Worker, browser and native setup client. CI also checks formatting, Clippy and a deployment dry run. Describe how you tested the change and any effects on existing single-owner installations.

New data types need an explicit read-only scope, a fixed Google endpoint, an allowlist of returned fields and synthetic tests for missing and zero values. Explain any changes to data access, storage, retention or logging in your pull request.

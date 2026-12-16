# Vela Browser update checker — what it is and exactly what is sent

## Behavior

- **Manual only.** Vela performs zero unsolicited update checks unless configured with `UPDATE_REPO` / `auto_update_notify`. Clicking **Check for updates** on
  `vela://about` calls `vela://api/update/check` (POST) and then polls
  `vela://api/update/status` (POST).
- **Report-only.** The checker answers one question: *is there a newer release, and
  where is it?* It never downloads, extracts, verifies, or installs anything. Applying
  an update is a manual user act documented in `docs/auto-update-design.md`
  (SHA-256 procedure, item 15).
- **Disabled by default.** The checker is active only when the `UPDATE_REPO` environment
  variable is set to `owner/name`. Beta builds ship without it set, so `vela://about`
  says "checking is disabled" instead of calling home. At release time the publisher sets
  `UPDATE_REPO` (e.g. `yehudaaadev/Vela-Browser`); no code path other than `configured_repo()` reads it.

## Exactly what is sent to the network

One HTTPS GET, issued through the OS `curl.exe` (no new HTTP dependency), on a detached
thread so the UI never blocks:

```text
GET https://api.github.com/repos/{owner}/{name}/releases/latest
User-Agent: oxyn-updater
```

- `{owner}/{name}` is the sanitized `UPDATE_REPO` value. Sanitisation
  (`update::sanitize_repo`) accepts only `owner/name` with alphanumeric/`-`/`_` segments
  (≤39 chars each), so the variable cannot smuggle a different URL, path, or query.
- **No authorization token, no cookies, no query parameters, no body.**
- **No identifiers of any kind**: no machine ID, username, version, or browsing data.
- The response is only parsed if ≤ 1 MiB; anything larger is refused.
- Unauthenticated GitHub API: rate-limited to 60 requests/hour per IP. One manual click
  is one request; this is a limitation to know, not a leak.

## What is received and what Vela does with it

From the JSON: `tag_name` (latest version), `html_url` (release page), `published_at`,
and `assets[].browser_download_url` (the Windows artifact, preferring `.msi` > `.exe` >
`.zip`). The version comparison is done **locally** in `update::is_newer`
(major/minor/patch, pre-release suffixes ignored — equal versions never nag). The About
page then shows either "Up to date (vX)" or "New version vX available" with the release
link. Nothing is fetched from the artifact URL.

## Threat model note (A7)

This satisfies `docs/threat-model.md` A7: a fake release page or tampered installer is
outside the checker's scope because the checker never installs. Manual SHA-256
verification of whatever a user chooses to download is the documented user procedure
(`docs/auto-update-design.md`, refreshed in item 15).

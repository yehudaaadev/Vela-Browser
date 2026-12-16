# Local crash reports

Vela writes crash reports to:

```
%LOCALAPPDATA%\Vela\crashes\
```

**Nothing is uploaded automatically.** There is no crash-reporting service, no
analytics endpoint, and no identifier in these files.

## What is written

| Event | File prefix | Contents |
| --- | --- | --- |
| Renderer process terminated (crash, OOM, killed, launch failure) | `oxyn-renderer_terminated-*.log` | Tab id, whether it was the active tab, termination reason, CEF error code/string, failing URL |
| Rust panic in the browser process | `oxyn-rust_panic-*.log` | Panic location, message, thread |
| Previous session ended without a clean shutdown | `oxyn-unclean_shutdown-*.log` | Previous PID and session marker |
| Startup refused or CEF failed to initialize | `oxyn-startup_refused-*.log`, `oxyn-cef_init_failed-*.log` | Reason |

Every report header includes Vela version, CEF version, bundled Chromium version,
sandbox state, PID, timestamp (UTC), and the URL (with newlines escaped).
No history, cookies, form data, or page content are included.

Reports are capped at 50 files; the oldest are deleted first.

## Limits (honest)

- A hard abort inside `libcef.dll` or a browser-process crash cannot be caught from
  Rust in this build; those leave only the next startup's `unclean_shutdown` report.
  No minidump is produced (see `docs/stage5-plan.md`, feasibility notes).
- The renderer crash report describes the *browser's view* of the termination; the
  renderer's own stack is not captured.

## Attaching a report to a GitHub issue

1. Open the Vela menu (top-right `...`) and choose **Open Crash Folder (local reports only)**,
   or open `%LOCALAPPDATA%\Vela\crashes\` in File Explorer.
2. Pick the newest `oxyn-*.log` file that matches the time of the problem.
3. **Read it first** — it contains the URL that crashed. Remove anything you do not
   want to publish (for example a private URL).
4. Open a new issue on the Vela Browser GitHub repository, describe what you were doing, and
   drag the `.log` file into the issue body to attach it.
5. Do not attach your whole `User Data` folder; it contains browsing data.

You can also run Vela with `--safe-mode` first when troubleshooting: it ignores your
settings, uses bundled filter lists only, and never starts the agent server.

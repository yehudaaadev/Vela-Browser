# Oxyn Stage 5 Plan — Beta Readiness

Status: **Proposed — awaiting approval. No Stage 5 code written yet.**
Baseline (verified in-tree, not from memory): `cef = "=158.1.0+158.0.7"` (`Cargo.toml`),
`oxyn-app` Win32 owner-drawn chrome + `oxyn://` scheme (`crates/oxyn-app/src/window.rs`,
`scheme.rs`, `cef_app.rs`), `oxyn-core` stores (bookmarks/history/downloads/session/permissions,
hand-rolled TOML config in `oxyn-app/src/config.rs`), `oxyn-tabs` pure tab state machine,
`oxyn-agent` MCP server (`rmcp = "=3.12.1"`, `policy.rs` conservative click/type gating,
native Win32 confirm dialogs), `oxyn-mcp-stdio` bridge, Brave `adblock = "=0.13.6"`.
Existing harnesses: `scripts/verify-agent.ps1`, `scripts/measure-memory.ps1`,
`scripts/audit-network.ps1`, `scripts/bundle-release.ps1`. CI: `.github/workflows/ci.yml`
(build/test/cargo-deny only — no audit, no clippy yet).

Rules kept from earlier stages: exact pinned versions read from the vendored crate source;
after every numbered item `cargo build --workspace` + `cargo test --workspace` pass;
small separate commits; real numbers only, no rounding in Oxyn's favour.

## 1. Proposed execution order

Order follows the request's numbering, with three deliberate moves explained below:
Part 2.1/2.6 (threat model + agent-can-never-touch-private/internal rule) land *before*
Part 6 builds task sessions on top of them, and the 2-hour soak (1.1) is scripted early
but its full run happens after the stability fixes it is meant to validate.

| # | Item | Source |
|---|------|--------|
| 1 | This plan (`docs/stage5-plan.md`) — approval gate | — |
| 2 | 1.4 Atomic writes everywhere + corrupted/missing-config tests | Part 1.4 |
| 3 | 1.5 `--safe-mode` (no agent, bundled filters only, defaults) | Part 1.5 |
| 4 | 1.2 Renderer-crash handling (`on_render_process_terminated`) + crash page | Part 1.2 |
| 5 | 1.3 Local crash reports (`%LOCALAPPDATA%\Oxyn\crashes\`, never uploaded) + "Open crash folder" | Part 1.3 |
| 6 | 1.1 Soak script (`scripts/soak-test.ps1`) + short smoke run; full 2 h run (§3) | Part 1.1 |
| 7 | 2.1 `docs/threat-model.md` | Part 2.1 |
| 8 | 2.2 `oxyn://` + IPC review and tests (CSP, spoofing, input validation) | Part 2.2 |
| 9 | 2.3 Path-traversal / injection review (bookmark import, filter update, config, download names) | Part 2.3 |
| 10 | 2.6 Hard rule: agent never operates on private windows / `oxyn://` / settings — pure policy fn + tests | Part 2.6 |
| 11 | 2.4 `cargo audit` / `cargo deny check` / `cargo clippy -- -D warnings` locally + in CI; parser fuzzing (§3) | Part 2.4 |
| 12 | 2.5 Adversarial agent test suite (hostile local pages, prompt injection, fake confirms, overlays) | Part 2.5 |
| 13 | 2.7 `docs/security-review.md` (checked / found / fixed / remains) | Part 2.7 |
| 14 | 3.1 Update checker only (manual, GitHub Releases API) + doc of exactly what is sent | Part 3.1 |
| 15 | 3.2 SHA-256 verification procedure (user doc) + refresh `docs/auto-update-design.md` (design only) | Part 3.2 |
| 16 | 3.3 Chromium-age warning made visible in chrome (not just `oxyn://about` + stderr) | Part 3.3 |
| 17 | 4.1 Baseline measurements (release): cold start, page load, idle CPU (10 tabs), memory vs Chrome (Brave if present) | Part 4.1 |
| 18 | 4.2 Startup profiling (timing instrumentation) → fix top 3 bottlenecks, before/after numbers | Part 4.2 |
| 19 | 4.3 Memory-pressure-aware sleeping (configurable, never-sleep rules preserved) | Part 4.3 |
| 20 | 4.4 Adblock update + cosmetic CSS off the UI thread (cache per-host CSS) | Part 4.4 |
| 21 | 4.5 README performance section (method, machine, caveats) | Part 4.5 |
| 22 | 5.1 Keyboard navigation + visible focus for the whole chrome | Part 5.1 |
| 23 | 5.2 Screen-reader support (see §3 limits) + Narrator test report | Part 5.2 |
| 24 | 5.3 High-contrast / text-scaling follow-Windows, theme consistency pass | Part 5.3 |
| 25 | 5.4 First-run welcome + search-engine choice (no tracking-heavy default silently preselected) | Part 5.4 |
| 26 | 5.5 String externalisation: English + Indonesian proof-of-concept for migrated strings | Part 5.5 |
| 27 | 6.1–6.4 Agent task sessions, per-task scoped domains, action previews, loop protection, Pause/Stop | Part 6.1–6.4 |
| 28 | 6.5 `page.get_text` + `page.find` (no arbitrary JS) | Part 6.5 |
| 29 | 6.6 `docs/agent-quickstart.md` (Claude Code, Cursor, generic MCP; HTTP + stdio; security checklist) | Part 6.6 |
| 30 | 7.1–7.3 README honesty pass, `docs/known-issues.md`, `ROADMAP.md`, `docs/release-checklist.md` | Part 7.1–7.3 |
| 31 | 7.4 Beta artifacts built locally + checksums; **tag only on your go-ahead, nothing published by me** | Part 7.4 |

Each row = one or a few small commits, build+test after each, short report per item.

## 2. What the current code already does (so Stage 5 doesn't redo it)

- **Atomic writes:** adblock engine cache already write-tmp-then-rename
  (`oxyn-adblock/src/lib.rs`). Everything else is direct `fs::write`: config
  (`oxyn-app/src/config.rs:316`), bookmarks/history/permissions/session (`oxyn-core`).
  Config load already tolerates missing file and bad values field-by-field
  (`load_persisted_config` → `PersistedConfig::default()`); tests for truncated/non-UTF-8
  files don't exist yet.
- **Internal-page isolation:** scheme factory rejects non-`oxyn://` referrers and
  non-main-frame requests except `oxyn://api/` (`scheme.rs` `create()`); `on_before_browse`
  blocks web→`oxyn://` navigation (`cef_app.rs`). CSP is
  `default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; img-src data:; connect-src 'self'`.
  State-changing `oxyn://api/*` routes exist and are reachable by GET as well as POST — item 8 audits this.
- **Agent gating:** `DomainPolicy` (allow/deny/allow-once, conservative click/type
  classification), occlusion check in `agent_bridge.rs` click path, native Win32 confirm
  dialogs (default button = Deny), kill switch, per-session token, audit log.
  Private windows already run agent-disabled (separate process, `tabs.rs`).
  There is **no explicit "forbidden URL" check** for `oxyn://`/internal pages in the
  agent bridge today — only scheme denial for navigation in `policy.rs`. Item 10 closes this.
- **Chromium age:** 90-day warning exists on `oxyn://about` and at startup on stderr only.
- **Sleeping tabs:** `oxyn-tabs` never sleeps active/pinned/audible; agent-controlled
  protection lives in `oxyn-app/src/tabs.rs` runtime state, not in the pure `TabManager` —
  item 19 has to thread that through without breaking the pure-state tests.

## 3. Feasibility against the pinned `cef-rs =158.1.0+158.0.7` (checked in vendored source)

Verified in `~/.cargo/registry/src/.../cef-158.1.0+158.0.7/src/bindings/x86_64_pc_windows_msvc.rs`:

- **Feasible directly**
  - Renderer crash: `RequestHandler::on_render_process_terminated(browser, status, error_code, error_string)`
    with `TerminationStatus` (`TS_PROCESS_CRASHED`, `TS_PROCESS_OOM`, `TS_LAUNCH_FAILED`, …).
    Plan: mark tab crashed, write crash report (item 5), show crash page with Reload;
    if the frame is dead, recreate the browser for that tab (same path as sleeping-tab wake).
  - `BrowserHost::set_accessibility_state` exists (web-content AX tree for Narrator).
  - Crash reports for *handled* events: panic hook (Rust panics only) + terminated-handler
    + unclean-shutdown marker detected at next startup. "Open crash folder" via `ShellExecuteW`.
  - Atomic writes: tmp-file-in-same-dir + `fs::rename`, mirroring the existing adblock pattern.
  - Memory pressure: `GlobalMemoryStatusEx` is available via the already-enabled
    `windows-sys 0.61` feature `Win32_System_Memory` (no dependency change).
  - Update checker with **zero new dependencies**: `oxyn-adblock` already shells out to
    `curl.exe` for filter updates; the same mechanism fetches
    `GET https://api.github.com/repos/<owner>/<repo>/releases/latest`. (Alternative: add a pinned
    HTTP client crate — new supply-chain surface; not recommended, see Risks.)
  - `page.get_text` / `page.find` without JS: reuse CDP `Accessibility.getFullAXTree`
    (already used by `page.snapshot`) and CDP `DOM.getDocument` text — no `Runtime.evaluate`.
- **Not feasible / no API — alternatives proposed instead of faking it**
  1. **GPU-process crash callback: does not exist** in this cef-rs version (no
     `on_gpu_process_*` in `App`/`BrowserProcessHandler`/`Client`). *Alternative:* after a
     renderer termination with GPU-ish error codes, and in `--safe-mode`, append
     `--disable-gpu` in `on_before_command_line_processing` (same mechanism already used for
     `--disable-direct-composition`); document that detection is inferential, not a callback.
  2. **Native minidumps of a hard CEF/browser-process abort: not reliably obtainable** from
     Rust (no SEH catching; cef-rs exposes no crash-reporter hook here). *Alternative:*
     local report = panic-hook output + last-events log + termination status/error + versions.
     Honest `docs/` note that a `libcef.dll` hard abort leaves only the unclean-shutdown
     marker report. (A `MiniDumpWriteDump` vectored-handler spike is possible but fragile;
     only if time remains after item 5, and labelled experimental.)
  3. **Full UIA provider for the owner-drawn tab strip: very large.** The strip and menu are
     owner-painted, not HWND controls. *Alternative:* real Win32 controls already expose
     MSAA/UIA UI Automation to Narrator by default (buttons, edits, dialogs — `WS_TABSTOP`
     already set); items 22–23 add keyboard focus model, focus-visible drawing, accessible
     names, and `set_accessibility_state(ENABLE)` for web content when a screen reader is
     present. A bespoke `IRawElementProviderSimple` for the tab strip is listed as a known
     limitation unless the Narrator pass shows it's blocking basic operation.
  4. **`cargo fuzz` on stable Rust: not runnable** (`cargo-fuzz` needs nightly + libFuzzer;
     neither `cargo-audit`, `cargo-deny`, nor `cargo-fuzz` is installed on this machine —
     `cargo clippy 0.1.98` is). *Alternative:* add `fuzz/` targets for the four parsers
     (bookmark HTML import, config parser, tracking-param stripper, agent request parsing)
     for future nightly use, **and** run a stable in-repo mutation harness (deterministic
     seeded corpus mangles fed to the same pure functions inside `cargo test`) so something
     real runs now. Both results reported honestly.
  5. **2-hour soak inside one working session:** the *script* is deliverable; a full 2 h run
     needs the machine unattended (user's desktop, real network, 30 sites — bot walls/consent
     banners will occur and must be logged, not hidden). Plan: script + 10-minute smoke run
     with real output during Stage 5, then the full 2 h run either as a long background run
     you leave going, or marked "script ready, full run pending your machine time" in the
     final summary. I will not claim a 2 h pass I didn't observe.
  6. **Narrator/visual verification is partly human:** I can launch Narrator and inspect
     UIA elements programmatically, but a real listen-through needs a person. Plan: automated
     UIA-tree inspection script + a manual checklist in the report; any step I can't observe
     is marked "not verified", not "works".
- **Blocker needing your input — update-checker repo slug:** this checkout has **no git
  remote**, so `<owner>/<repo>` for `api.github.com/repos/...` is unknown and I will not
  guess a URL. Item 14 needs the slug (or approval to ship the checker disabled until the
  constant `UPDATE_REPO` is set at release time).

## 4. Risks

- **Soak/perf/Narrator steps depend on this machine's interactive desktop and network**
  (i5-10400, 15.8 GB, Windows — same host as the Stage 4 benchmark; Chrome installed,
  Brave not installed as of last check). Numbers will be what they are.
- **New CI jobs** (audit/clippy) may surface pre-existing warnings/findings; fixing them is
  in scope for item 11, but a large clippy backlog would grow that commit — reported, not hidden.
- **Task sessions (Part 6) touch server + bridge + chrome together** — the highest-risk
  change. Mitigation: keep `BrowserBridge` additions as defaulted trait methods, keep all
  policy logic in pure `oxyn-agent` functions with unit tests, verify with the existing
  `verify-agent.ps1` suite after each step.
- **"Stop is immediate" boundary:** a tool call already inside a native confirm dialog or a
  CDP round-trip finishes or times out (15 s UI timeout today); Pause/Stop take effect at
  the next tool entry. This residual window will be documented, not papered over.
- **Config format additions** (memory-pressure threshold, update-check opt-in, first-run
  flag, locale) must stay backward-compatible with the hand-rolled parser; old files must
  load with defaults. Covered by item 2 tests.
- **Beta tag changes the workspace version** (`0.2.0` → `0.3.0-beta.1` proposed). Cargo
  accepts prerelease versions; the release workflow triggers on `v*` tags — I will prepare
  artifacts and the tag locally only, and hand publication to you (Part 7.4).

## 5. Definition-of-done mapping

Every "Definition of done" bullet maps to items above; the final Stage 5 summary will
report per-bullet: works / rough / not verified (with reason). No bullet will be marked
done on the basis of a script existing but not run, or a test written but not executed.

## 6. Decisions I need from you before coding

1. **Repo slug** for the GitHub Releases update checker (see §3 blocker), or "ship disabled".
2. **Soak test:** approve script + short smoke run now, full 2 h run left as a background/
   your-machine run? (Recommended.)
3. **Fuzzing:** stable mutation harness now + `fuzz/` targets for later nightly use?
   (Recommended.) Or: install nightly here and run real `cargo fuzz`?
4. **Narrator:** automated UIA inspection by me + manual listen-through by you where noted?
5. **Beta version:** `0.3.0-beta.1` — approve, or pick another number?

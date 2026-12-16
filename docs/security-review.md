# Vela Browser security review — Stage 5 baseline

Companion to `docs/threat-model.md` (adversary definitions A1–A7). This document records
what was checked during Stage 5, what was found, what was fixed in-tree, and what remains
open as of `v0.3.0-beta.1`. Claims are file-referenced; findings are linked to the commit
that fixed them.

Method: manual code audit per plan item, `cargo deny check`, `cargo audit`,
`cargo clippy --workspace --all-targets -- -D warnings`, deterministic seeded parser
mutation harness, and the adversarial agent suite (`cargo test` +
`scripts/verify-agent.ps1` on a real build). No external security firm, no fuzz runtime
beyond the seeded harness (see "Remains").

## 1. What was checked

| Area | What was checked | Where | Item / commit |
| --- | --- | --- | --- |
| State writes | Every file under `%LOCALAPPDATA%\Vela` written atomically (temp + fsync + rename); corrupted/truncated/non-UTF-8 config falls back to defaults | `oxyn-core/src/atomic.rs`, `oxyn-app/src/config.rs` | 2, `962a389` |
| Crashes | Per-tab renderer isolation, local crash page, local-only crash reports (50-file cap, never uploaded), unclean-shutdown marker | `oxyn-app/src/{tabs,cef_app,crash}.rs` | 4–5, `c8cb33a`, `1ebbc7b` |
| Soak | 10-minute scripted SMOKE RUN: 8 tabs, memory/handle/proc counts, crash dir empty | `scripts/soak-test.ps1` | 6 |
| Threat model | A1–A7 written from code, not memory | `docs/threat-model.md` | 7, `37a31eb` |
| `vela://` IPC | CSP, referrer/frame restrictions, POST-only state-changing routes, URL/body caps, no script interpolation (data-* attrs), `javascript:`/`data:` popup block | `oxyn-app/src/{scheme,cef_app}.rs` | 8, `4117007` |
| Path traversal / injection | Download-name sanitisation (path/colon/control, 255 cap), session-restore gated to http(s), adblock filter update rejects >64 MiB lists | `oxyn-app/src/tabs.rs`, `oxyn-adblock` | 9, `2db4fb9` |
| Agent isolation | `is_forbidden_agent_url` (no `vela://`, `file://`, `javascript:`, `data:`), enforced in tab open/navigate and click/type; private windows refuse agent tabs entirely | `oxyn-agent/src/policy.rs`, `oxyn-app/src/tabs.rs` | 10, `2a9a2e7` |
| Audit/deny/clippy/fuzz | `cargo deny check` green; `cargo audit` 0 vulnerabilities (1 allowed warning); clippy `-D warnings` clean; seeded mutation harness on 4 hand-written parsers; nightly libFuzzer targets pinned in `fuzz/` | `a7d06d5` | 11 |
| Adversarial agent | Prompt injection, forged framing markers, fake confirms, hostile local pages, overlays, disguised sensitive fields | `crates/oxyn-agent/tests/adversarial_test.rs` | 12, `09dd8b7` |

## 2. What was found and fixed

| # | Finding | Severity | Fix (commit) |
| --- | --- | --- | --- |
| S1 | Chunked-transfer decoder in `oxyn-mcp-stdio` sliced a `&str` by byte index; a chunk length landing mid-UTF-8 sequence **panicked the bridge** (found by the seeded mutation harness, item 11) | Medium | Byte-wise decode + `from_utf8_lossy` (`a7d06d5`); regression test `chunk_length_landing_mid_utf8_does_not_panic` |
| S2 | `oxyn://api/*` state-changing routes were reachable via GET | Medium | POST-only enforcement, 405 otherwise (`4117007`) |
| S3 | `https-warning` page and permission-removal UI interpolated user-controlled text into inline `onclick`/href attributes — stored XSS via crafted URL/URL-encoded bookmark | High | data-* attributes + `addEventListener`, no script interpolation (`4117007`) |
| S4 | Download filenames from web pages reached the filesystem unsanitised (path separators, `..`, control chars, `:`) | High | `sanitize_display_name` for user and agent downloads (`2db4fb9`) |
| S5 | Session restore could re-open arbitrary `file:`/`oxyn:`/`javascript:` URLs from a tampered session file | Medium | `is_restorable_url` gates to http(s) only (`2db4fb9`) |
| S6 | Adblock filter-list update had no size cap (disk-DoS / oversized list) | Low | 64 MiB reject cap (`2db4fb9`) |
| S7 | Agent policy had no explicit forbidden-URL gate: a click/type on a tab sitting on `oxyn://`/`file://`/`javascript:`/`data:` could pass domain checks | High | `is_forbidden_agent_url` + bridge-level denial, incl. `private_window` check (`2a9a2e7`) |
| S8 | Snapshot framing was forgeable: page-controlled element names/values, page title and URL were embedded **unescaped**, so a hostile page could emit `<<<END_UNTRUSTED_PAGE_CONTENT>>>` and present its own text as trusted output | High | `escape_framing_chars` on all page-controlled text in `format_ax_tree` (`09dd8b7`) |
| S9 | On a *trusted* domain, a link whose href used `file:`/`oxyn://`/`about:`/`blob:` fell through to "simple link → Allow" (only `javascript:`/`data:` were special-cased) | Medium | Any non-web/relative href now requires confirmation (`09dd8b7`) |
| S10 | Confirmation-dialog prompts embedded attacker-controlled labels; multi-line/ANSI label could fake dialog chrome or instructions to the user | Medium | `sanitize_dialog_text` (control chars flattened, 300-char cap) (`09dd8b7`) |
| S11 | Overlay attack surface: click hit-test did not account for the target's own descendants/children in the "covered" verdict | Medium | `is_node_or_descendant` descendant allowance + unit tests (`09dd8b7`) |
| S12 | 6 clippy errors + 7 warnings across the workspace (incl. manual `Option::map`, let-else, needless return in Win32 wrappers) | Low | clippy `-D warnings` clean, HWND wrappers keep safe signatures with a scoped `allow` and rationale (`a7d06d5`) |

## 3. What remains open

Known and accepted for beta; each has an owner path, not a hand-wave.

| # | Residual risk | Why it stays | Path to closure |
| --- | --- | --- | --- |
| R1 | **Prompt injection is mitigated, not solved.** A user who clicks *Allow once* on a hostile prompt authorises that one action. | Design: native confirms with default **Deny** are the boundary; Vela cannot know which web action is "harmless". | Documented in `docs/agent-quickstart.md` + this doc; task sessions (items 27–29) shrink per-task scope. |
| R2 | **CEF/Chromium memory unsafety.** The renderer is Chromium; its CVEs are out of Vela's control. | Vendor reality. | Chromium-age warning surfaced in chrome (item 16); follow CEF security releases; beta checksums let users pin what they installed (item 31). |
| R3 | **Same-user malware** can read the 256-bit token file and drive the agent while it runs. | No OS-level IPC isolation in beta. | Threat model A3 names the upgrade: named pipe/ALPC channel with explicit DACL. |
| R4 | **Parse bugs in hand-written parsers.** Seeded mutation harness runs under `cargo test` (512 mutants × 4 parsers) and `fuzz/` holds nightly libFuzzer targets, but nightly/libFuzzer is **not installed on this machine**, so those targets are pinned, not executed. | Toolchain limit, stated honestly. | Run `cargo +nightly fuzz run` on a nightly toolchain before/after release; the stable harness already caught one real panic (S1). |
| R5 | **`cargo audit` not previously in the loop.** Installed and run: 0 vulnerabilities, 1 allowed warning (`chrono` RUSTSEC-2026-0543 "unmaintained", transitive via `rmcp`; no fixed upgrade). | Upstream maintenance status. | Track the advisory; re-audit in CI on every dependency bump. |
| R6 | **Overlay/hit-test coverage is unit-level, not real-CEF.** The occlusion logic is tested on CDP-shaped JSON, not against a live renderer. | No headless CEF in CI. | `scripts/verify-agent.ps1` exercises the real path on a release build; add to manual QA rows A6/A7 in `docs/qa-checklist.md`. |
| R7 | **Full 2-hour soak is pending user machine time.** The scripted 10-minute SMOKE RUN passed (exit 0, no crash reports); the long soak is meant to validate the stability fixes over 2 h. | Wall-clock. | Run `scripts/soak-test.ps1` for the full duration on the user's machine. |
| R8 | **Update channel ships disabled.** `UPDATE_REPO` unset, no git remote in checkout; the checker only *checks*, never installs (A7). | Intentional for beta. | Enable at release with documented SHA-256 procedure (items 14–15, 31). |

## 4. What was deliberately not done

- No external/penetration-test firm; this is a first-party review.
- No memory-safety or binary-hardening changes to CEF itself (out of scope, R2).
- No extension sandbox — extensions are out of scope for Vela.
- No macOS/Linux/mobile security story — Windows-only ship.
- No claim of protection against a compromised OS font/rendering stack.

## 5. Sign-off gate for beta

Beta ships when: R7 (full 2 h soak) is green, clippy/audit/deny stay clean, and the
manual adversarial rows A1–A8 in `docs/qa-checklist.md` are `PASS` on a release build.
`docs/known-issues.md` (item 30) must carry R1, R2, R3, R4, R5 verbatim as "known, by
design" so beta users are not surprised.

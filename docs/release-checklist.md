# Oxyn Release Checklist

Use this checklist before tagging and publishing a beta or stable release.

## 1. Version & Metadata

- [ ] Workspace version bumped in `Cargo.toml` (`[workspace.package] version`).
- [ ] `CHANGELOG.md` updated with release date and summary of user-visible changes.
- [ ] `BUNDLED_CHROMIUM_RELEASE_DATE` in `crates/oxyn-app/src/scheme.rs` matches the pinned `cef` version in `Cargo.toml` and is < 90 days old.
- [ ] `docs/known-issues.md` and `README.md` reflect current status honestly (no unverified claims).

## 2. Automated Quality & Security Gates

- [ ] `cargo test --workspace` passes with 0 failures.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes with 0 warnings.
- [ ] `cargo deny check` (if installed) / CI `cargo-deny` and `cargo-audit` jobs pass.
- [ ] `scripts/verify-agent.ps1` passes against the release bundle.
- [ ] `scripts/audit-network.ps1` shows no unexpected Oxyn background telemetry.

## 3. Release Artifacts & Integrity

- [ ] Sandboxed Windows release bundle built via `scripts/bundle-release.ps1` (`target\release\bundle\oxyn-app.exe` + `oxyn-app.dll` + CEF runtime).
- [ ] `oxyn-mcp-stdio.exe` built in release mode (`cargo build --release -p oxyn-mcp-stdio`) and included in the portable package.
- [ ] Portable archive (`oxyn-<version>-windows-x64-portable.zip`) created locally.
- [ ] `SHA256SUMS.txt` generated with `Get-FileHash -Algorithm SHA256` for every release artifact.
- [ ] Optional: Inno Setup installer built from `installer/oxyn.iss` (requires `ISCC.exe`).
- [ ] Optional: Authenticode signature verified per `docs/code-signing.md` (when signing cert is configured).

## 4. Manual Spot Checks

- [ ] Fresh profile launch shows `oxyn://welcome` without preselecting a tracking-heavy search engine.
- [ ] `oxyn://about` shows `CEF sandbox: ACTIVE` and expected Chromium version.
- [ ] `--safe-mode` starts cleanly with agent disabled and bundled filters only.
- [ ] Private window (`Ctrl+Shift+N`) starts isolated with agent disabled.

## 5. Tag & Publish (Human Action Only)

- [ ] Review `git log` and local artifacts in `dist/`.
- [ ] Create annotated tag `git tag -a v<version> -m "Oxyn <version>"` only after explicit maintainer approval.
- [ ] Push tag to remote and upload artifacts + `SHA256SUMS.txt` to GitHub Releases.

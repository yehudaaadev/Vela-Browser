# Updating CEF and Chromium in Vela Browser

Keeping Chromium/CEF up to date is critical for browser security.

## Checking the Bundled Version

Open `vela://about` (or run `vela.exe`). Vela displays the bundled CEF and Chromium versions and warns if the bundled Chromium release date exceeds the configured threshold (default: `90` days).

## Automated Bump Script

Use `scripts/bump-cef.ps1` to update the pinned `cef` crate version in `Cargo.toml`, update the embedded Chromium release date metadata, export matching CEF binaries, and run `cargo build` + `cargo test`:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bump-cef.ps1 -CefVersion "158.1.0+158.0.7" -ReleaseDate "2026-12-01"
```

## Manual Checklist After Bumping

1. Verify `export-cef-dir --force "$env:USERPROFILE\.local\share\cef"` matches the new `cef` crate version.
2. Run `cargo build --workspace` and `cargo test --workspace`.
3. Run `scripts/bundle-release.ps1` and verify `target\release\bundle\vela.exe` launches with CEF sandbox ACTIVE.
4. Run `scripts/verify-agent.ps1`.
5. Update `CHANGELOG.md` and `THIRD_PARTY_NOTICES.md` if Chromium/CEF notices changed.

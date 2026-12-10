# Oxyn Auto-Update Design Proposal (Not Yet Implemented)

This document describes the proposed design for future updates in Oxyn. Auto-update is **not** implemented in Stage 4, and Oxyn performs **zero** silent background update checks.

## Design Goals

1. **No silent third-party network calls**: Update checks occur only when the user explicitly clicks "Check for Updates" (or opts in via Settings).
2. **Signed manifest + signed artifacts**:
   - The update check fetches a single static JSON manifest over HTTPS from the official GitHub Releases endpoint (or a dedicated signed release channel).
   - Manifest includes `version`, `cef_version`, `published_at`, `installer_url`, `sha256`, and a detached **Minisign / Ed25519 signature** verified against a public key embedded in `oxyn-app`.
   - On Windows, the downloaded installer is also verified via Authenticode signature (`WinVerifyTrust`) when code signing is enabled.
3. **User-controlled application**:
   - Download runs in the background only after user confirmation, verifies SHA-256 + Ed25519 signature before launching, and applies on next restart.

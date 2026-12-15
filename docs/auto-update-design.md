# Oxyn Updates: Manual SHA-256 Verification and Future Auto-Update Design

Updated for Stage 5 (Part 3.2).

## 1. Current Status (Beta)

- **Manual check only**: Oxyn ships with a report-only update checker triggered exclusively by clicking **Check for updates** on `oxyn://about` (see [docs/update-check.md](update-check.md)). It makes zero silent background requests and never downloads or executes anything.
- **Manual installation**: Until signed auto-updates are implemented, users download releases manually and verify integrity with SHA-256 before running an installer or extracting a portable archive.

## 2. User Procedure: Verifying a Release with SHA-256 (Windows)

Every GitHub Release publishes a `SHA256SUMS.txt` file alongside the Windows installer (`.exe` / `.msi`) and portable archive (`.zip`).

### Step 1: Download both the artifact and `SHA256SUMS.txt`

Place both files in the same folder (for example, `Downloads`).

### Step 2: Compute the local SHA-256 hash

In PowerShell:

```powershell
Get-FileHash -Algorithm SHA256 .\oxyn-0.3.0-beta.1-windows-x64.zip
```

Or in Command Prompt (`cmd.exe`):

```cmd
certutil -hashfile oxyn-0.3.0-beta.1-windows-x64.zip SHA256
```

### Step 3: Compare against `SHA256SUMS.txt`

Open `SHA256SUMS.txt` or compare automatically in PowerShell:

```powershell
$file = "oxyn-0.3.0-beta.1-windows-x64.zip"
$expected = (Select-String -Path .\SHA256SUMS.txt -Pattern ([regex]::Escape($file)) | Select-Object -First 1).Line.Split(' ', [System.StringSplitOptions]::RemoveEmptyEntries)[0]
$actual = (Get-FileHash -Algorithm SHA256 ".\$file").Hash
if ($actual.Equals($expected, [System.StringComparison]::OrdinalIgnoreCase)) {
    Write-Host "MATCH: $actual"
} else {
    Write-Error "MISMATCH! expected=$expected actual=$actual"
}
```

If the hashes do **not** match, delete the downloaded file and do not run it.

### Limitations of SHA-256 alone

SHA-256 protects against corrupted downloads and tampering on a mirror or CDN when `SHA256SUMS.txt` is obtained from the canonical GitHub Release page over HTTPS. It does **not** protect against a compromised GitHub account that replaces both the binary and `SHA256SUMS.txt`. Full provenance requires Authenticode code signing (see [docs/code-signing.md](code-signing.md)) and out-of-band Ed25519 manifest signing (below).

## 3. Signed Manifest & Staged Verification Implementation (`0.4.0`)

`crates/oxyn-app/src/update.rs` implements the core signed-update verification primitives while keeping network checks strictly opt-in / manual:

1. **Signed update manifest (`SignedUpdateManifest` + `verify_and_parse_manifest`)**:
   - JSON manifest (`version`, `cef_version`, `published_at`, `artifact_url`, `sha256`, `size_bytes`) verified against a detached 64-byte **Ed25519** signature via `ring::signature::ED25519`.
   - Supports dual-key rotation (`trusted_pubkeys: &[[u8; 32]]`).
   - Enforces `https://` artifact URLs, 64-character hex SHA-256, `0 < size_bytes <= 512 MiB`, and downgrade protection (rejects manifests with `version <= current_version` or `published_at < current_build_published_at`).
2. **Two-layer binary verification (`verify_downloaded_artifact`)**:
   - Streaming SHA-256 (`ring::digest::SHA256`) + exact byte-length check.
   - Windows Authenticode signature verification via `WinVerifyTrust` (`verify_authenticode`) when `require_authenticode = true`.
3. **Staged download (`stage_verified_update`)**:
   - Downloads to `<updates_dir>/oxyn-update-<version>.<ext>.part`, verifies exact size + SHA-256 + optional Authenticode, and atomically promotes to the staged path (deleting `.part` on any failure). Running binaries are never overwritten in place.

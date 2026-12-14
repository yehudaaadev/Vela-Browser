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

## 3. Future Auto-Update Design (Design Only — Not Implemented)

When Oxyn adds built-in update installation post-beta, it will follow these constraints:

1. **Explicit opt-in / no silent telemetry**:
   - Default remains manual check, or explicit user opt-in for periodic checks (configurable interval, zero machine IDs or cookies).
2. **Signed update manifest**:
   - Endpoint serves a static JSON manifest (`version`, `cef_version`, `published_at`, `artifact_url`, `sha256`, `size_bytes`) plus a detached **Ed25519 / Minisign** signature (`manifest.json.minisig`).
   - The verification public key is embedded in `oxyn-app` at compile time. Key rotation uses a dual-signed transition manifest.
   - Downgrade protection: reject any manifest whose version is lower than the running binary or whose `published_at` is older than the current build.
3. **Two-layer binary verification before execution**:
   - Download to a temporary file in `%LOCALAPPDATA%\Oxyn\updates\` with atomic rename.
   - Verify exact byte length and SHA-256 against the verified manifest.
   - On Windows, verify Authenticode signature via `WinVerifyTrust` once code signing is active.
4. **Staged apply with rollback**:
   - Never overwrite running binaries in place. Prompt the user to restart; apply via an updater helper after the main browser process exits, keeping the previous version directory for one clean launch before pruning.

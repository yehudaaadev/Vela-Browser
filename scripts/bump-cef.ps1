param(
    [Parameter(Mandatory = $true)]
    [string]$CefVersion,
    [Parameter(Mandatory = $true)]
    [string]$ReleaseDate
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$cargoToml = Join-Path $repoRoot "Cargo.toml"
$readme = Join-Path $repoRoot "README.md"

# 1. Update pinned cef version in Cargo.toml
$content = Get-Content $cargoToml -Raw
$updated = [regex]::Replace(
    $content,
    'cef\s*=\s*\{\s*version\s*=\s*"=[0-9]+\.[0-9]+\.[0-9]+\+[0-9]+\.[0-9]+\.[0-9]+"',
    "cef = { version = `"=$CefVersion`""
)
if ($updated -eq $content) {
    Write-Warning "Cargo.toml cef version was already $CefVersion or pattern did not match."
} else {
    Set-Content -Path $cargoToml -Value $updated -NoNewline
    Write-Host "Updated Cargo.toml cef version to =$CefVersion"
}

# 2. Update Chromium release date marker in oxyn-app scheme.rs if present
$schemeRs = Join-Path $repoRoot "crates\oxyn-app\src\scheme.rs"
if (Test-Path $schemeRs) {
    $sc = Get-Content $schemeRs -Raw
    $sc2 = [regex]::Replace(
        $sc,
        'BUNDLED_CHROMIUM_RELEASE_DATE:\s*&str\s*=\s*"[0-9]{4}-[0-9]{2}-[0-9]{2}"',
        "BUNDLED_CHROMIUM_RELEASE_DATE: &str = `"$ReleaseDate`""
    )
    if ($sc2 -ne $sc) {
        Set-Content -Path $schemeRs -Value $sc2 -NoNewline
        Write-Host "Updated BUNDLED_CHROMIUM_RELEASE_DATE to $ReleaseDate"
    }
}

# 3. Export CEF binaries and rebuild
$cefDir = Join-Path $env:USERPROFILE ".local\share\cef"
Write-Host "Installing export-cef-dir --version $CefVersion..."
cargo install export-cef-dir --version $CefVersion
if ($LASTEXITCODE -ne 0) { throw "cargo install export-cef-dir failed" }

export-cef-dir --force $cefDir
if ($LASTEXITCODE -ne 0) { throw "export-cef-dir failed" }

$env:CEF_PATH = $cefDir
$env:PATH = "$env:PATH;$cefDir"

cargo update -p cef
cargo build --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo build --workspace failed" }
cargo test --workspace
if ($LASTEXITCODE -ne 0) { throw "cargo test --workspace failed" }

Write-Host "CEF bump to $CefVersion complete and verified."

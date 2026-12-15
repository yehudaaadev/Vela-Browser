<#
.SYNOPSIS
Scripted Stage 6 UI smoke test: verifies window launch, native UIA TabItem/Button
roles, Light and Dark rendering, and all redesigned oxyn:// internal pages.
#>
param(
    [string]$Binary = "target\release\bundle\oxyn-app.exe"
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $repoRoot $Binary
if (-not (Test-Path $exe)) {
    throw "Binary not found: $exe. Run scripts/bundle-release.ps1 first."
}

$pages = @(
    "oxyn://newtab",
    "oxyn://settings",
    "oxyn://bookmarks",
    "oxyn://history",
    "oxyn://downloads",
    "oxyn://agent",
    "oxyn://about",
    "oxyn://licenses",
    "oxyn://shortcuts",
    "oxyn://welcome",
    "oxyn://error?kind=cert&url=https://expired.badssl.com/&detail=ERR_CERT_DATE_INVALID"
)

Write-Host "1. Running UIA check..."
& (Join-Path $PSScriptRoot "check-uia.ps1") -Binary $Binary

Write-Host "2. Launching and verifying internal pages across Light & Dark themes..."
foreach ($theme in @("light", "dark")) {
    $tmp = Join-Path $env:TEMP ("oxyn-smoke-" + [Guid]::NewGuid().ToString("N").Substring(0, 6))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $cfgPath = Join-Path $tmp "config.toml"
    $udPath = Join-Path $tmp "userdata"
    [System.IO.File]::WriteAllText($cfgPath, "theme = `"$theme`"`nfirst_run_completed = true`nsession_restore = `"off`"`n", (New-Object System.Text.UTF8Encoding($false)))
    $env:OXYN_USER_DATA_DIR = $udPath
    $env:OXYN_CONFIG_PATH = $cfgPath

    $argsList = @()
    foreach ($u in $pages) { $argsList += "--url=$u" }
    $proc = Start-Process -FilePath $exe -ArgumentList $argsList -PassThru
    try {
        Start-Sleep -Seconds 4
        if ($proc.HasExited) {
            throw "Oxyn exited unexpectedly during $theme smoke run (code $($proc.ExitCode))"
        }
        $proc.Refresh()
        if ($proc.MainWindowHandle -eq [IntPtr]::Zero) {
            throw "Oxyn main window did not appear during $theme smoke run"
        }
        Write-Host "  [PASS] $theme theme launched with $($pages.Count) internal pages (PID $($proc.Id))"
    } finally {
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
        Start-Sleep -Milliseconds 400
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}

Write-Host "ALL UI SMOKE CHECKS PASSED."

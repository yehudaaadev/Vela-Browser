<#
.SYNOPSIS
Builds Oxyn in release mode with the Windows CEF sandbox enabled and creates a
runnable bundle at target\release\bundle\oxyn-app.exe (bootstrap.exe + oxyn-app.dll).
#>
param(
    [switch]$DebugProfile,
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$profileDir = if ($DebugProfile) { "debug" } else { "release" }
if (-not $OutDir) {
    $OutDir = Join-Path $repoRoot "target\$profileDir\bundle"
}

$buildArgs = @("build", "-p", "oxyn-app", "--lib")
if (-not $DebugProfile) {
    $buildArgs += "--release"
}

Write-Host "Building oxyn-app cdylib ($profileDir, sandbox enabled)..."
Push-Location $repoRoot
try {
    & cargo @buildArgs
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }
} finally {
    Pop-Location
}

$targetDir = Join-Path $repoRoot "target\$profileDir"
$cefDir = if ($env:CEF_PATH -and (Test-Path $env:CEF_PATH)) {
    $env:CEF_PATH
} else {
    $targetDir
}

$bootstrap = Join-Path $cefDir "bootstrap.exe"
if (-not (Test-Path $bootstrap)) {
    throw "bootstrap.exe not found in $cefDir"
}

$dllSrc = Join-Path $targetDir "oxyn_app.dll"
if (-not (Test-Path $dllSrc)) {
    throw "oxyn_app.dll not found in $targetDir"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

# Copy CEF runtime files (DLLs, .pak, .dat, .bin) excluding standalone .exe helpers.
Get-ChildItem $cefDir -File | Where-Object { $_.Extension -ne ".exe" } | ForEach-Object {
    Copy-Item $_.FullName -Destination (Join-Path $OutDir $_.Name) -Force
}
$localesSrc = Join-Path $cefDir "locales"
if (Test-Path $localesSrc) {
    $localesDst = Join-Path $OutDir "locales"
    New-Item -ItemType Directory -Force -Path $localesDst | Out-Null
    Copy-Item (Join-Path $localesSrc "*") -Destination $localesDst -Force
}

Copy-Item $bootstrap -Destination (Join-Path $OutDir "oxyn-app.exe") -Force
Copy-Item $dllSrc -Destination (Join-Path $OutDir "oxyn-app.dll") -Force
Copy-Item (Join-Path $repoRoot "crates\oxyn-app\oxyn-app.exe.manifest") `
    -Destination (Join-Path $OutDir "oxyn-app.exe.manifest") -Force
$icoSrc = Join-Path $repoRoot "assets\branding\oxyn.ico"
if (Test-Path $icoSrc) {
    Copy-Item $icoSrc -Destination (Join-Path $OutDir "oxyn.ico") -Force
}

Write-Host "Sandboxed bundle ready: $(Join-Path $OutDir 'oxyn-app.exe')"

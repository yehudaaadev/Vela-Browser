<#
.SYNOPSIS
Installs a custom CEF binary directory (compiled with proprietary_codecs=true and
ffmpeg_branding=Chrome) into %USERPROFILE%\.local\share\cef-codecs, sets CEF_PATH,
and rebuilds the Vela release bundle.
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$CustomCefDir
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot

if (-not (Test-Path (Join-Path $CustomCefDir "libcef.dll"))) {
    throw "libcef.dll not found in $CustomCefDir"
}

$destDir = Join-Path $env:USERPROFILE ".local\share\cef-codecs"
New-Item -ItemType Directory -Force -Path $destDir | Out-Null

Write-Host "Syncing custom CEF runtime to $destDir..."
Copy-Item (Join-Path $CustomCefDir "*") -Destination $destDir -Recurse -Force

$env:CEF_PATH = $destDir
$env:PATH = "$destDir;$env:PATH"

Write-Host "Building Vela bundle with custom CEF codecs..."
& (Join-Path $PSScriptRoot "bundle-release.ps1")
if ($LASTEXITCODE -ne 0) { throw "bundle-release.ps1 failed ($LASTEXITCODE)" }

Write-Host "Done. Vela bundle built with custom CEF at $destDir."

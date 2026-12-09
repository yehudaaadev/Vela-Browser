<#
.SYNOPSIS
Compares total memory usage of all Oxyn processes across the same 10 tabs with
ad/tracker blocking and sleeping tabs OFF vs ON.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure-memory.ps1
#>
param(
    [string]$Binary = "target\debug\oxyn-app.exe",
    [int]$LoadWaitSecs = 20,
    [int]$SleepTimeoutSecs = 30,
    [int]$PostSleepWaitSecs = 25
)

$ErrorActionPreference = "Stop"

$urls = @(
    "https://www.theguardian.com/international",
    "https://www.bbc.com/news",
    "https://www.w3schools.com/html/",
    "https://www.forbes.com/",
    "https://www.ign.com/",
    "https://techcrunch.com/",
    "https://www.theverge.com/",
    "https://en.wikipedia.org/wiki/Rust_(programming_language)",
    "https://github.com/tauri-apps/cef-rs",
    "https://news.ycombinator.com/"
)

$repoRoot = Split-Path -Parent $PSScriptRoot
$exePath = Join-Path $repoRoot $Binary
if (-not (Test-Path $exePath)) {
    throw "Binary not found: $exePath. Build first with 'cargo build -p oxyn-app'."
}

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class Win32Close {
    public const uint WM_CLOSE = 0x0010;
    [DllImport("user32.dll")]
    public static extern bool PostMessageW(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
}
"@

function Get-OxynMemoryStats {
    $procs = @(Get-Process -Name "oxyn-app" -ErrorAction SilentlyContinue)
    $wsBytes = ($procs | Measure-Object -Property WorkingSet64 -Sum).Sum
    $privBytes = ($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum
    if (-not $wsBytes) { $wsBytes = 0 }
    if (-not $privBytes) { $privBytes = 0 }
    [PSCustomObject]@{
        ProcessCount = $procs.Count
        WorkingSetMB = [math]::Round($wsBytes / 1MB, 1)
        PrivateMB    = [math]::Round($privBytes / 1MB, 1)
    }
}

function Stop-OxynCleanly {
    param($MainProc)
    if ($MainProc -and -not $MainProc.HasExited) {
        $p = Get-Process -Id $MainProc.Id -ErrorAction SilentlyContinue
        if ($p -and $p.MainWindowHandle -ne [IntPtr]::Zero) {
            [Win32Close]::PostMessageW($p.MainWindowHandle, [Win32Close]::WM_CLOSE, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            Start-Sleep -Seconds 3
        }
    }
    Get-Process -Name "oxyn-app" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
}

function Run-Scenario {
    param([string]$Label, [string[]]$ExtraArgs, [bool]$MeasureAfterSleep)

    Get-Process -Name "oxyn-app" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    $tempBase = Join-Path $env:TEMP ("oxyn-bench-" + $Label.ToLower().Replace(" ", "-"))
    if (Test-Path $tempBase) { Remove-Item -Recurse -Force $tempBase }
    $userData = Join-Path $tempBase "userdata"
    $cfgFile = Join-Path $tempBase "config.toml"

    $env:OXYN_USER_DATA_DIR = $userData
    $env:OXYN_CONFIG_PATH = $cfgFile
    if ($env:CEF_PATH) {
        $env:PATH = "$env:PATH;$env:CEF_PATH"
    }

    $argList = @()
    $argList += $ExtraArgs
    foreach ($u in $urls) {
        $argList += "--url=$u"
    }

    Write-Host "=== Scenario: $Label (10 tabs) ==="
    $proc = Start-Process -FilePath $exePath -ArgumentList $argList -PassThru
    try {
        Start-Sleep -Seconds $LoadWaitSecs
        $loaded = Get-OxynMemoryStats
        Write-Host ("  After {0}s load:   procs={1}  WorkingSet={2} MB  Private={3} MB" -f $LoadWaitSecs, $loaded.ProcessCount, $loaded.WorkingSetMB, $loaded.PrivateMB)

        $slept = $null
        if ($MeasureAfterSleep) {
            Start-Sleep -Seconds $PostSleepWaitSecs
            $slept = Get-OxynMemoryStats
            Write-Host ("  After +{0}s sleep: procs={1}  WorkingSet={2} MB  Private={3} MB" -f $PostSleepWaitSecs, $slept.ProcessCount, $slept.WorkingSetMB, $slept.PrivateMB)
        }
        return [PSCustomObject]@{
            Label  = $Label
            Loaded = $loaded
            Slept  = $slept
        }
    } finally {
        Stop-OxynCleanly -MainProc $proc
        if (Test-Path $tempBase) { Remove-Item -Recurse -Force $tempBase -ErrorAction SilentlyContinue }
    }
}

$offResult = Run-Scenario -Label "OFF (no adblock, no sleep)" -ExtraArgs @("--no-adblock", "--sleep-timeout=0") -MeasureAfterSleep $false
$onResult  = Run-Scenario -Label "ON (adblock + sleep)" -ExtraArgs @("--sleep-timeout=$SleepTimeoutSecs") -MeasureAfterSleep $true

Write-Host ""
Write-Host "=== SUMMARY (10 tabs) ==="
Write-Host ("Baseline (OFF):              procs={0}  WorkingSet={1} MB  Private={2} MB" -f $offResult.Loaded.ProcessCount, $offResult.Loaded.WorkingSetMB, $offResult.Loaded.PrivateMB)
Write-Host ("Adblock ON (before sleep):   procs={0}  WorkingSet={1} MB  Private={2} MB" -f $onResult.Loaded.ProcessCount, $onResult.Loaded.WorkingSetMB, $onResult.Loaded.PrivateMB)
Write-Host ("Adblock + Sleeping tabs ON:  procs={0}  WorkingSet={1} MB  Private={2} MB" -f $onResult.Slept.ProcessCount, $onResult.Slept.WorkingSetMB, $onResult.Slept.PrivateMB)

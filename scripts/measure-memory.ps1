<#
.SYNOPSIS
Honest memory benchmark comparing Oxyn (3 scenarios) against Chrome and Brave (if installed)
using the exact same 10 URLs, isolated user profiles, and wait times.
Measures total private memory (PrivateMemorySize64) and working set across all child processes.

.EXAMPLE
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\measure-memory.ps1
#>
param(
    [string]$Binary = "target\release\bundle\oxyn-app.exe",
    [switch]$SkipReleaseBuild,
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

if (-not $SkipReleaseBuild -and $Binary -eq "target\release\bundle\oxyn-app.exe") {
    Write-Host "Ensuring release sandboxed bundle is up to date..."
    & (Join-Path $PSScriptRoot "bundle-release.ps1")
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to build release bundle"
    }
}

if (-not (Test-Path $exePath)) {
    throw "Binary not found: $exePath"
}

function Get-ProcessTreeIds([int]$RootPid, [string]$ProfileMarker) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, CommandLine
    $ids = New-Object 'System.Collections.Generic.HashSet[int]'
    $null = $ids.Add($RootPid)

    if ($ProfileMarker) {
        foreach ($p in $all) {
            if ($p.CommandLine -and $p.CommandLine.IndexOf($ProfileMarker, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
                $null = $ids.Add([int]$p.ProcessId)
            }
        }
    }

    $changed = $true
    while ($changed) {
        $changed = $false
        foreach ($p in $all) {
            if ($ids.Contains([int]$p.ParentProcessId) -and (-not $ids.Contains([int]$p.ProcessId))) {
                $null = $ids.Add([int]$p.ProcessId)
                $changed = $true
            }
        }
    }
    return @($ids)
}

function Get-TreeMemoryStats([int]$RootPid, [string]$ProfileMarker) {
    $pids = Get-ProcessTreeIds -RootPid $RootPid -ProfileMarker $ProfileMarker
    $procs = @()
    foreach ($pidVal in $pids) {
        $gp = Get-Process -Id $pidVal -ErrorAction SilentlyContinue
        if ($gp) { $procs += $gp }
    }
    $wsBytes = ($procs | Measure-Object -Property WorkingSet64 -Sum).Sum
    $privBytes = ($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum
    if (-not $wsBytes) { $wsBytes = 0 }
    if (-not $privBytes) { $privBytes = 0 }
    return [PSCustomObject]@{
        ProcessCount = $procs.Count
        WorkingSetMB = [math]::Round($wsBytes / 1MB, 1)
        PrivateMB    = [math]::Round($privBytes / 1MB, 1)
    }
}

function Stop-ProcessTree([int]$RootPid, [string]$ProfileMarker) {
    $pids = Get-ProcessTreeIds -RootPid $RootPid -ProfileMarker $ProfileMarker
    foreach ($pidVal in $pids) {
        Stop-Process -Id $pidVal -Force -ErrorAction SilentlyContinue
    }
    Start-Sleep -Seconds 1
}

function Run-OxynScenario {
    param([string]$Label, [string[]]$ExtraArgs, [bool]$MeasureAfterSleep)

    $slug = $Label.ToLower() -replace '[^a-z0-9]+', '-'
    $tempBase = Join-Path $env:TEMP ("oxyn-bench-" + $slug + "-" + [Guid]::NewGuid().ToString("N").Substring(0, 6))
    New-Item -ItemType Directory -Force -Path $tempBase | Out-Null
    $userData = Join-Path $tempBase "userdata"
    $cfgFile = Join-Path $tempBase "config.toml"

    $env:OXYN_USER_DATA_DIR = $userData
    $env:OXYN_CONFIG_PATH = $cfgFile

    $argList = @()
    $argList += $ExtraArgs
    foreach ($u in $urls) {
        $argList += "--url=$u"
    }

    Write-Host "=== $Label (10 tabs) ==="
    $proc = Start-Process -FilePath $exePath -ArgumentList $argList -PassThru
    try {
        Start-Sleep -Seconds $LoadWaitSecs
        $loaded = Get-TreeMemoryStats -RootPid $proc.Id -ProfileMarker $tempBase
        Write-Host ("  After {0}s load:   procs={1}  Private={2} MB  WorkingSet={3} MB" -f $LoadWaitSecs, $loaded.ProcessCount, $loaded.PrivateMB, $loaded.WorkingSetMB)

        $slept = $null
        if ($MeasureAfterSleep) {
            Start-Sleep -Seconds $PostSleepWaitSecs
            $slept = Get-TreeMemoryStats -RootPid $proc.Id -ProfileMarker $tempBase
            Write-Host ("  After +{0}s sleep: procs={1}  Private={2} MB  WorkingSet={3} MB" -f $PostSleepWaitSecs, $slept.ProcessCount, $slept.PrivateMB, $slept.WorkingSetMB)
        }
        return [PSCustomObject]@{
            Browser      = $Label
            ProcessCount = if ($slept) { $slept.ProcessCount } else { $loaded.ProcessCount }
            PrivateMB    = if ($slept) { $slept.PrivateMB } else { $loaded.PrivateMB }
            WorkingSetMB = if ($slept) { $slept.WorkingSetMB } else { $loaded.WorkingSetMB }
            LoadedPrivMB = $loaded.PrivateMB
        }
    } finally {
        Stop-ProcessTree -RootPid $proc.Id -ProfileMarker $tempBase
        Remove-Item -Recurse -Force $tempBase -ErrorAction SilentlyContinue
    }
}

function Run-ChromiumBrowser {
    param([string]$Name, [string]$BrowserExe)

    $tempBase = Join-Path $env:TEMP ("oxyn-bench-" + $Name.ToLower() + "-" + [Guid]::NewGuid().ToString("N").Substring(0, 6))
    New-Item -ItemType Directory -Force -Path $tempBase | Out-Null

    $argList = @(
        "--user-data-dir=$tempBase",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-sync"
    ) + $urls

    Write-Host "=== $Name (10 tabs, fresh profile) ==="
    $proc = Start-Process -FilePath $BrowserExe -ArgumentList $argList -PassThru
    try {
        Start-Sleep -Seconds $LoadWaitSecs
        $stats = Get-TreeMemoryStats -RootPid $proc.Id -ProfileMarker $tempBase
        Write-Host ("  After {0}s load:   procs={1}  Private={2} MB  WorkingSet={3} MB" -f $LoadWaitSecs, $stats.ProcessCount, $stats.PrivateMB, $stats.WorkingSetMB)
        return [PSCustomObject]@{
            Browser      = $Name
            ProcessCount = $stats.ProcessCount
            PrivateMB    = $stats.PrivateMB
            WorkingSetMB = $stats.WorkingSetMB
            LoadedPrivMB = $stats.PrivateMB
        }
    } finally {
        Stop-ProcessTree -RootPid $proc.Id -ProfileMarker $tempBase
        Remove-Item -Recurse -Force $tempBase -ErrorAction SilentlyContinue
    }
}

$cs = Get-CimInstance Win32_ComputerSystem
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
$os = Get-CimInstance Win32_OperatingSystem
Write-Host ("Machine: {0} | RAM: {1} GB | OS: {2} ({3})" -f $cpu.Name.Trim(), [math]::Round($cs.TotalPhysicalMemory / 1GB, 1), $os.Caption.Trim(), $os.Version)
Write-Host ("Tabs: {0} | LoadWait: {1}s | SleepTimeout: {2}s | PostSleepWait: {3}s" -f $urls.Count, $LoadWaitSecs, $SleepTimeoutSecs, $PostSleepWaitSecs)
Write-Host ""

$summary = New-Object System.Collections.Generic.List[object]

$summary.Add((Run-OxynScenario -Label "Oxyn (a) awake, adblock OFF" -ExtraArgs @("--no-adblock", "--sleep-timeout=0") -MeasureAfterSleep $false))
$summary.Add((Run-OxynScenario -Label "Oxyn (b) awake, adblock ON" -ExtraArgs @("--sleep-timeout=0") -MeasureAfterSleep $false))
$summary.Add((Run-OxynScenario -Label "Oxyn (c) adblock ON + sleep" -ExtraArgs @("--sleep-timeout=$SleepTimeoutSecs") -MeasureAfterSleep $true))

$chromePaths = @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:LOCALAPPDATA\Google\Chrome\Application\chrome.exe"
)
$chromeExe = $chromePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($chromeExe) {
    $summary.Add((Run-ChromiumBrowser -Name "Google Chrome" -BrowserExe $chromeExe))
} else {
    Write-Host "Google Chrome not installed; skipping."
}

$bravePaths = @(
    "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe",
    "${env:ProgramFiles(x86)}\BraveSoftware\Brave-Browser\Application\brave.exe",
    "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe"
)
$braveExe = $bravePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($braveExe) {
    $summary.Add((Run-ChromiumBrowser -Name "Brave" -BrowserExe $braveExe))
} else {
    Write-Host "Brave not installed; skipping."
}

Write-Host ""
Write-Host "=== Summary ==="
$summary | Format-Table -AutoSize

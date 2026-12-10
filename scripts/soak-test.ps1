<#
.SYNOPSIS
    Oxyn soak test: continuous tab churn plus periodic memory/handle sampling.

.DESCRIPTION
    Runs the real Oxyn binary against a local test server, opens/navigates/closes tabs
    through the MCP agent bridge every cycle, and records per-cycle samples of:

      * process-tree count (browser + renderers + GPU + utility)
      * total private memory (MB) and working set (MB)
      * total handle count
      * MCP responsiveness
      * crash reports written during the run

    The report is honest by construction: it prints the observed values, the linear
    growth rate (least squares over samples), and explicitly says when the run was
    shorter than the requested duration. A 10-minute run is a smoke run, not a
    2-hour soak; the script labels it accordingly.

    Nothing is uploaded. All output stays in the temp folder it prints at the end.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\soak-test.ps1 -Minutes 10

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts\soak-test.ps1 -Minutes 120 -Release
#>
param(
    [int]$Minutes = 120,
    [switch]$Release,
    [switch]$SkipBundle,
    [int]$CycleSeconds = 30,
    [int]$SampleSeconds = 30,
    [int]$AgentPort = 43195,
    [int]$TestPagePort = 43196,
    [int]$MaxOpenTabs = 8
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$profileDir = if ($Release) { "release" } else { "debug" }
$exePath = Join-Path $repoRoot "target\$profileDir\bundle\oxyn-app.exe"

if (-not $SkipBundle -or -not (Test-Path $exePath)) {
    Write-Host "Bundling oxyn-app ($profileDir)..."
    $bundleScript = Join-Path $PSScriptRoot "bundle-release.ps1"
    if ($Release) { & $bundleScript } else { & $bundleScript -DebugProfile }
    if ($LASTEXITCODE -ne 0) { throw "Failed to bundle oxyn-app" }
}
if (-not (Test-Path $exePath)) { throw "Binary not found: $exePath" }

$requestedEnd = (Get-Date).AddMinutes($Minutes)
$isFullSoak = $Minutes -ge 120
$tempRoot = Join-Path $env:TEMP ("oxyn-soak-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tempRoot -Force | Out-Null
$csvPath = Join-Path $tempRoot "samples.csv"
$reportPath = Join-Path $tempRoot "report.txt"
$stderrPath = Join-Path $tempRoot "stderr.log"
$crashDir = Join-Path $tempRoot "crashes"

$env:OXYN_USER_DATA_DIR = Join-Path $tempRoot "userdata"
$env:OXYN_CONFIG_PATH = Join-Path $tempRoot "config.toml"
$env:OXYN_AUDIT_LOG_PATH = Join-Path $tempRoot "agent-audit.log"
$env:OXYN_AGENT_TOKEN_PATH = Join-Path $tempRoot "agent-session.token"
$env:OXYN_CRASH_DIR = $crashDir

if ($env:CEF_PATH) { $env:PATH = "$env:PATH;$env:CEF_PATH" }
$env:PATH = "$(Split-Path -Parent $exePath);$env:PATH"

function Start-LocalTestServer([int]$Port) {
    $rs = [RunspaceFactory]::CreateRunspace()
    $rs.Open()
    $ps = [PowerShell]::Create()
    $ps.Runspace = $rs
    $null = $ps.AddScript({
        param($Port)
        $listener = New-Object System.Net.HttpListener
        $listener.Prefixes.Add("http://127.0.0.1:$Port/")
        $listener.Start()
        $styles = "<style>body{font-family:Segoe UI,sans-serif;margin:24px;max-width:900px}" +
            ".card{border:1px solid #ccc;border-radius:8px;padding:16px;margin:12px 0}" +
            ".tall{height:20000px;background:repeating-linear-gradient(#eee 0 40px,#fafafa 40px 80px)}</style>"
        try {
            while ($listener.IsListening) {
                $ctx = $listener.GetContext()
                $path = $ctx.Request.Url.AbsolutePath
                if ($path -eq "/__stop") { $ctx.Response.StatusCode = 200; $ctx.Response.Close(); break }
                $num = 1
                if ($path -match '^/page(\d+)$') { $num = [int]$Matches[1] }
                $cards = -join (1..60 | ForEach-Object {
                    "<div class='card'><h2>Card $_ on page $num</h2><p>Lorem ipsum dolor sit amet, consectetur adipiscing elit. " +
                    "Sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.</p></div>"
                })
                $body = "<!doctype html><html><head><meta charset='utf-8'><title>Soak page $num</title>$styles</head>" +
                    "<body><h1>Oxyn soak page $num</h1><p><a href='/page1'>page 1</a> | <a href='/page2'>page 2</a> | " +
                    "<a href='/page3'>page 3</a></p>$cards<div class='tall'></div></body></html>"
                $bytes = [System.Text.Encoding]::UTF8.GetBytes($body)
                $ctx.Response.ContentType = "text/html; charset=utf-8"
                $ctx.Response.ContentLength64 = $bytes.Length
                $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
                $ctx.Response.Close()
            }
        } catch {}
        finally { $listener.Close() }
    }).AddArgument($Port)
    $async = $ps.BeginInvoke()
    return @{ PS = $ps; RS = $rs; Async = $async }
}

function Stop-LocalTestServer($Srv, [int]$Port) {
    try { $null = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/__stop" -TimeoutSec 2 -UseBasicParsing -ErrorAction SilentlyContinue } catch {}
    try { $Srv.PS.EndInvoke($Srv.Async) } catch {}
    try { $Srv.PS.Dispose() } catch {}
    try { $Srv.RS.Close(); $Srv.RS.Dispose() } catch {}
}

function Invoke-Mcp([int]$Port, [string]$Token, [hashtable]$Body, [string]$SessionId = $null, [int]$TimeoutSec = 20) {
    $headers = @{
        "Authorization" = "Bearer $Token"
        "Accept"        = "application/json, text/event-stream"
    }
    if ($SessionId) { $headers["mcp-session-id"] = $SessionId }
    $json = $Body | ConvertTo-Json -Depth 10 -Compress
    $resp = Invoke-WebRequest -Uri "http://127.0.0.1:$Port/mcp" -Method Post -Headers $headers `
        -ContentType "application/json" -Body $json -UseBasicParsing -TimeoutSec $TimeoutSec
    return @{ Status = $resp.StatusCode; Content = $resp.Content; SessionId = $resp.Headers["mcp-session-id"] }
}

function Get-ProcessTreeIds([int]$RootPid, [string]$Marker) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, CommandLine
    $ids = New-Object 'System.Collections.Generic.HashSet[int]'
    $null = $ids.Add($RootPid)
    if ($Marker) {
        foreach ($p in $all) {
            if ($p.CommandLine -and $p.CommandLine.IndexOf($Marker, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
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

function Get-TreeSample([int]$RootPid, [string]$Marker) {
    $ids = Get-ProcessTreeIds -RootPid $RootPid -Marker $Marker
    $private = [long]0
    $working = [long]0
    $handles = [long]0
    $count = 0
    foreach ($id in $ids) {
        $gp = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($null -eq $gp) { continue }
        $private += $gp.PrivateMemorySize64
        $working += $gp.WorkingSet64
        $handles += $gp.HandleCount
        $count++
    }
    return [PSCustomObject]@{
        Procs         = $count
        PrivateMB     = [Math]::Round($private / 1MB, 1)
        WorkingSetMB  = [Math]::Round($working / 1MB, 1)
        Handles       = $handles
    }
}

function Get-CrashReportNames([string]$Dir) {
    if (-not (Test-Path $Dir)) { return @() }
    return @(Get-ChildItem -Path $Dir -Filter "oxyn-*.log" -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
}

# ---------------------------------------------------------------- start Oxyn
New-Item -ItemType Directory -Path $crashDir -Force | Out-Null
@(
    "agent_enabled = true",
    "agent_port = $AgentPort",
    "agent_allowed_domains = [`"127.0.0.1`"]",
    "session_restore = `"off`"",
    "history_enabled = false"
) | Set-Content -Path $env:OXYN_CONFIG_PATH -Encoding utf8

$srv = Start-LocalTestServer -Port $TestPagePort
$baseUrl = "http://127.0.0.1:$TestPagePort"
$inst = $null
$samples = New-Object System.Collections.Generic.List[object]
$script:lastCycleError = ""
$stopReason = "requested duration elapsed"

try {
    Write-Host "Oxyn soak test"
    Write-Host "  binary:   $exePath"
    Write-Host "  duration: $Minutes minute(s)$(if (-not $isFullSoak) { ' [short run: smoke, not a 2-hour soak]' })"
    Write-Host "  cycle:    every $CycleSeconds s, sample every $SampleSeconds s"
    Write-Host "  output:   $tempRoot"
    Write-Host ""

    $proc = Start-Process -FilePath $exePath -ArgumentList @("--enable-agent", "--agent-port=$AgentPort") `
        -RedirectStandardError $stderrPath -PassThru
    $inst = $proc

    $token = $null
    $deadline = (Get-Date).AddSeconds(45)
    while ((Get-Date) -lt $deadline) {
        if ($proc.HasExited) { throw "Oxyn exited during startup (code $($proc.ExitCode)); see $stderrPath" }
        if (Test-Path $env:OXYN_AGENT_TOKEN_PATH) {
            $t = Get-Content $env:OXYN_AGENT_TOKEN_PATH -Raw -ErrorAction SilentlyContinue
            if ($t -and $t.Trim().Length -ge 32) { $token = $t.Trim(); break }
        }
        Start-Sleep -Milliseconds 250
    }
    if (-not $token) { throw "No agent token after 45 s; see $stderrPath" }

    $init = Invoke-Mcp -Port $AgentPort -Token $token -Body @{
        jsonrpc = "2.0"; id = 1; method = "initialize"
        params = @{ protocolVersion = "2025-03-26"; capabilities = @{}; clientInfo = @{ name = "oxyn-soak"; version = "1.0" } }
    }
    $sid = $init.SessionId
    $null = Invoke-Mcp -Port $AgentPort -Token $token -SessionId $sid -Body @{ jsonrpc = "2.0"; method = "notifications/initialized" }

    $crashesBefore = Get-CrashReportNames -Dir $crashDir
    $startTime = Get-Date
    $marker = $env:OXYN_USER_DATA_DIR
    $openTabs = New-Object System.Collections.Generic.List[int]
    $nextId = 100
    $cycle = 0
    $mcpFailures = 0
    $lastSample = [datetime]::MinValue

    "timestamp,elapsed_min,cycle,procs,private_mb,workingset_mb,handles,agent_ok" |
        Set-Content -Path $csvPath -Encoding utf8

    function New-Id { $script:nextId++; return $script:nextId }

    function Open-Tab([string]$Url) {
        $resp = Invoke-Mcp -Port $AgentPort -Token $token -SessionId $sid -Body @{
            jsonrpc = "2.0"; id = (New-Id); method = "tools/call"
            params = @{ name = "tabs.open"; arguments = @{ url = $Url } }
        }
        $m = [regex]::Match($resp.Content, '\\?"tab_id\\?"\s*:\s*(\d+)')
        if ($m.Success) { return [int]$m.Groups[1].Value }
        throw ("tabs.open returned no tab_id: " + $resp.Content.Substring(0, [Math]::Min(200, $resp.Content.Length)))
    }

    # Prime to a steady tab count so the first and last samples are comparable.
    Write-Host "Priming $MaxOpenTabs tabs..."
    for ($i = 1; $i -le $MaxOpenTabs; $i++) {
        $openTabs.Add((Open-Tab "$baseUrl/page$((($i - 1) % 3) + 1)?prime=$i"))
    }
    Start-Sleep -Seconds 5
    $startTime = Get-Date
    $crashesBefore = Get-CrashReportNames -Dir $crashDir

    while ($true) {
        $now = Get-Date
        if ($now -ge $requestedEnd) { break }
        if ($proc.HasExited) { $stopReason = "Oxyn exited early (code $($proc.ExitCode))"; break }

        # ---- one churn cycle (open one, close the oldest: tab count stays constant)
        $cycle++
        $agentOk = $true
        try {
            $pageNum = (($cycle - 1) % 3) + 1
            $pageUrl = "$baseUrl/page${pageNum}?c=${cycle}"

            $tabId = Open-Tab $pageUrl
            $openTabs.Add($tabId)

            $null = Invoke-Mcp -Port $AgentPort -Token $token -SessionId $sid -Body @{
                jsonrpc = "2.0"; id = (New-Id); method = "tools/call"
                params = @{ name = "tabs.navigate"; arguments = @{ tab_id = $tabId; url = "$pageUrl&nav=1" } }
            }
            $null = Invoke-Mcp -Port $AgentPort -Token $token -SessionId $sid -Body @{
                jsonrpc = "2.0"; id = (New-Id); method = "tools/call"
                params = @{ name = "page.scroll"; arguments = @{ tab_id = $tabId; dx = 0; dy = 600 } }
            }

            while ($openTabs.Count -gt $MaxOpenTabs) {
                $old = $openTabs[0]
                $openTabs.RemoveAt(0)
                $null = Invoke-Mcp -Port $AgentPort -Token $token -SessionId $sid -Body @{
                    jsonrpc = "2.0"; id = (New-Id); method = "tools/call"
                    params = @{ name = "tabs.close"; arguments = @{ tab_id = $old } }
                }
            }
        } catch {
            $agentOk = $false
            $mcpFailures++
            $script:lastCycleError = $_.Exception.Message
        }

        # ---- one sample (throttled)
        if (($now - $lastSample).TotalSeconds -ge $SampleSeconds -or $samples.Count -eq 0) {
            $s = Get-TreeSample -RootPid $proc.Id -Marker $marker
            $elapsed = [Math]::Round(($now - $startTime).TotalMinutes, 2)
            $row = [PSCustomObject]@{
                Timestamp = $now.ToString("s")
                ElapsedMin = $elapsed
                Cycle = $cycle
                Procs = $s.Procs
                PrivateMB = $s.PrivateMB
                WorkingSetMB = $s.WorkingSetMB
                Handles = $s.Handles
                AgentOk = $agentOk
            }
            $samples.Add($row)
            ("{0},{1},{2},{3},{4},{5},{6},{7}" -f $row.Timestamp, $row.ElapsedMin, $row.Cycle,
                $row.Procs, $row.PrivateMB, $row.WorkingSetMB, $row.Handles, ([int]$agentOk)) |
                Add-Content -Path $csvPath -Encoding utf8
            $lastSample = $now
            Write-Host ("[{0}] t={1,6:N1}m procs={2} private={3,8:N1} MB ws={4,8:N1} MB handles={5}" -f
                $now.ToString("HH:mm:ss"), $elapsed, $s.Procs, $s.PrivateMB, $s.WorkingSetMB, $s.Handles)
        }

        Start-Sleep -Seconds ([Math]::Max(1, $CycleSeconds))
    }
}
finally {
    $endTime = Get-Date
    $cleanExit = $false
    if ($inst -and -not $inst.HasExited) {
        # Ask the browser window to close so the app shuts down cleanly.
        try {
            $inst.Refresh()
            if ($inst.MainWindowHandle -ne [IntPtr]::Zero) {
                Add-Type -Namespace OxynSoak -Name W -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll", SetLastError=true)]
public static extern bool PostMessageW(System.IntPtr hWnd, uint msg, System.IntPtr wParam, System.IntPtr lParam);
'@ -ErrorAction SilentlyContinue
                $null = [OxynSoak.W]::PostMessageW($inst.MainWindowHandle, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)
            }
        } catch {}
        if (-not $inst.WaitForExit(20000)) {
            try { Stop-Process -Id $inst.Id -Force -ErrorAction SilentlyContinue } catch {}
        } else { $cleanExit = $true }
    }

    if ($samples.Count -gt 0) {
        $crashesAfter = Get-CrashReportNames -Dir $crashDir
        $newCrashes = @($crashesAfter | Where-Object { $crashesBefore -notcontains $_ })

        $first = $samples[0]
        $last = $samples[$samples.Count - 1]
        $peakPrivate = ($samples | Measure-Object -Property PrivateMB -Maximum).Maximum
        $peakWs = ($samples | Measure-Object -Property WorkingSetMB -Maximum).Maximum
        $peakProcs = ($samples | Measure-Object -Property Procs -Maximum).Maximum
        $peakHandles = ($samples | Measure-Object -Property Handles -Maximum).Maximum
        $agentFailSamples = ($samples | Where-Object { $_.AgentOk -eq 0 }).Count

        # Least-squares slope in MB/min over the sampled private memory.
        $n = $samples.Count
        $sumX = 0.0; $sumY = 0.0; $sumXY = 0.0; $sumXX = 0.0
        foreach ($r in $samples) {
            $x = [double]$r.ElapsedMin; $y = [double]$r.PrivateMB
            $sumX += $x; $sumY += $y; $sumXY += $x * $y; $sumXX += $x * $x
        }
        $denom = ($n * $sumXX) - ($sumX * $sumX)
        $slope = if ($n -ge 2 -and [Math]::Abs($denom) -gt 0.0001) {
            (($n * $sumXY) - ($sumX * $sumY)) / $denom
        } else { 0.0 }
        $durationMin = [Math]::Round(($endTime - $startTime).TotalMinutes, 2)
        $stderrText = if (Test-Path $stderrPath) { Get-Content $stderrPath -Raw } else { "" }
        $errorLines = @($stderrText -split "`r?`n" | Where-Object { $_ -match '\[oxyn\].*(error|failed|crash)' })

        $label = if ($isFullSoak -and $stopReason -eq "requested duration elapsed") {
            "FULL SOAK"
        } else {
            "SMOKE RUN (not a full 2-hour soak)"
        }

        $lines = @(
            "Oxyn soak test report",
            "=====================",
            "classification:    $label",
            "requested minutes: $Minutes",
            "actual minutes:    $durationMin",
            "stop reason:       $stopReason",
            "clean shutdown:    $cleanExit",
            "",
            "samples:           $n  ($csvPath)",
            "churn cycles:      $cycle",
            "MCP cycle errors:  $mcpFailures   failed samples: $agentFailSamples",
            "last cycle error:  $(if ($script:lastCycleError) { $script:lastCycleError } else { 'none' })",
            "",
            "procs        first=$($first.Procs) last=$($last.Procs) peak=$peakProcs",
            "private MB   first=$($first.PrivateMB) last=$($last.PrivateMB) peak=$peakPrivate slope=$([Math]::Round($slope,3)) MB/min",
            "workingsetMB first=$($first.WorkingSetMB) last=$($last.WorkingSetMB) peak=$peakWs",
            "handles      first=$($first.Handles) last=$($last.Handles) peak=$peakHandles",
            "",
            "crash reports written during run: $($newCrashes.Count)",
            $(if ($newCrashes.Count -gt 0) { "  " + ($newCrashes -join "`n  ") } else { "  none" }),
            "stderr error-ish lines: $($errorLines.Count)",
            $(if ($errorLines.Count -gt 0) { ($errorLines | Select-Object -First 5 | ForEach-Object { "  $_" }) -join "`n" } else { "  none" }),
            "",
            "Interpretation rules used here:",
            "  * This measures one machine and one page set; it is not a proof of no leaks.",
            "  * A positive private-memory slope with a flat working set is usually allocator",
            "    retention/renderer churn, not necessarily a leak. Compare with a longer run.",
            "  * Only '$label' above describes run length; do not quote a smoke run as a soak."
        )
        $lines | Set-Content -Path $reportPath -Encoding utf8
        $lines | ForEach-Object { Write-Host $_ }
    } else {
        Write-Host "No samples collected; see $stderrPath"
    }

    if ($srv) { Stop-LocalTestServer -Srv $srv -Port $TestPagePort }
    Write-Host ""
    Write-Host "Artifacts kept in: $tempRoot"
}

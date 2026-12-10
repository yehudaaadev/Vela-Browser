param(
    [int]$DurationSeconds = 12,
    [string]$Url = "oxyn://newtab"
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $repoRoot "target\release\bundle\oxyn-app.exe"
if (-not (Test-Path $exe)) {
    $exe = Join-Path $repoRoot "target\debug\bundle\oxyn-app.exe"
}
if (-not (Test-Path $exe)) {
    throw "No bundled oxyn-app.exe found. Run scripts/bundle-release.ps1 first."
}

$tmpData = Join-Path $env:TEMP ("oxyn-net-audit-" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpData | Out-Null
$env:OXYN_USER_DATA_DIR = $tmpData
$env:OXYN_CONFIG_PATH = Join-Path $tmpData "config.toml"

$proc = Start-Process -FilePath $exe -ArgumentList "--url=$Url" -PassThru
$seen = @{}

try {
    $deadline = (Get-Date).AddSeconds($DurationSeconds)
    while ((Get-Date) -lt $deadline) {
        $pids = @($proc.Id) + (Get-CimInstance Win32_Process -Filter "ParentProcessId = $($proc.Id)" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty ProcessId)
        $conns = Get-NetTCPConnection -ErrorAction SilentlyContinue | Where-Object { $pids -contains $_.OwningProcess -and $_.RemoteAddress -notin @("0.0.0.0", "::", "127.0.0.1", "::1") }
        foreach ($c in $conns) {
            $key = "$($c.RemoteAddress):$($c.RemotePort)"
            if (-not $seen.ContainsKey($key)) {
                $seen[$key] = $c.State
            }
        }
        Start-Sleep -Milliseconds 400
    }
} finally {
    if (-not $proc.HasExited) {
        Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    }
    Remove-Item -Path $tmpData -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Host "Outgoing non-loopback TCP connections observed during $DurationSeconds s on '$Url':"
if ($seen.Count -eq 0) {
    Write-Host "  (none)"
} else {
    $seen.GetEnumerator() | Sort-Object Name | ForEach-Object {
        Write-Host "  $($_.Key) ($($_.Value))"
    }
}

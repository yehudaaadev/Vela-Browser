<#
.SYNOPSIS
Captures Light and Dark screenshots of the live Oxyn window into docs/screenshots/stage6/.
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$Name,
    [string]$Url = "vela://newtab",
    [string]$Binary = "target\release\bundle\vela.exe",
    [int]$WaitSeconds = 3,
    [string]$OutSubdir = "stage6",
    [switch]$EnableAgent
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class OxynShot {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT lpRect);

    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);
}
"@

$repoRoot = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $repoRoot $Binary
if (-not (Test-Path $exe)) {
    throw "Binary not found: $exe"
}

$outDir = Join-Path $repoRoot "docs\screenshots\$OutSubdir"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

foreach ($theme in @("light", "dark")) {
    $tmp = Join-Path $env:TEMP ("oxyn-shot-" + [Guid]::NewGuid().ToString("N").Substring(0, 8))
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $cfgPath = Join-Path $tmp "config.toml"
    $udPath = Join-Path $tmp "userdata"
    $agentLine = if ($EnableAgent) { "agent_enabled = true" } else { "agent_enabled = false" }
    $cfgContent = @(
        "theme = `"$theme`"",
        "first_run_completed = true",
        "session_restore = `"off`"",
        $agentLine
    ) -join "`n"
    [System.IO.File]::WriteAllText($cfgPath, $cfgContent, (New-Object System.Text.UTF8Encoding($false)))

    $env:OXYN_USER_DATA_DIR = $udPath
    $env:OXYN_CONFIG_PATH = $cfgPath

    $argsList = @("--url=$Url")
    if ($EnableAgent) { $argsList += "--enable-agent" }
    $proc = Start-Process -FilePath $exe -ArgumentList $argsList -PassThru
    try {
        $deadline = (Get-Date).AddSeconds(15)
        $rect = New-Object OxynShot+RECT
        while ((Get-Date) -lt $deadline) {
            $proc.Refresh()
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
                $null = [OxynShot]::GetWindowRect($proc.MainWindowHandle, [ref]$rect)
                if (($rect.Right - $rect.Left) -ge 600 -and ($rect.Bottom - $rect.Top) -ge 400) {
                    break
                }
            }
            Start-Sleep -Milliseconds 150
        }
        if ($proc.MainWindowHandle -eq [IntPtr]::Zero) {
            throw "Oxyn window did not appear for $Name ($theme)"
        }
        $null = [OxynShot]::ShowWindow($proc.MainWindowHandle, 9)
        $null = [OxynShot]::SetForegroundWindow($proc.MainWindowHandle)
        Start-Sleep -Seconds $WaitSeconds

        $null = [OxynShot]::GetWindowRect($proc.MainWindowHandle, [ref]$rect)
        $w = [Math]::Max(320, $rect.Right - $rect.Left)
        $h = [Math]::Max(240, $rect.Bottom - $rect.Top)

        $bmp = New-Object System.Drawing.Bitmap($w, $h)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        try {
            $hdc = $g.GetHdc()
            try {
                # PW_RENDERFULLCONTENT (2) captures Win32 chrome + DWM/CEF GPU content even if occluded.
                $ok = [OxynShot]::PrintWindow($proc.MainWindowHandle, $hdc, 2)
            } finally {
                $g.ReleaseHdc($hdc)
            }
            if (-not $ok) {
                $g.CopyFromScreen($rect.Left, $rect.Top, 0, 0, (New-Object System.Drawing.Size($w, $h)))
            }
        } finally {
            $g.Dispose()
        }
        $outPath = Join-Path $outDir "$Name-$theme.png"
        $bmp.Save($outPath, [System.Drawing.Imaging.ImageFormat]::Png)
        $bmp.Dispose()
        Write-Host "Saved: $outPath (${w}x${h})"
    } finally {
        if (-not $proc.HasExited) {
            Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
        }
        Start-Sleep -Milliseconds 400
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }
}

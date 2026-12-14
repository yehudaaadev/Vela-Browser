<#
.SYNOPSIS
Inspects the live Windows UI Automation (UIA) tree of Oxyn's top chrome to verify
keyboard-focusable native HWND controls (tabs, navigation buttons, address bar, menu).
#>
param(
    [string]$Binary = "target\release\bundle\oxyn-app.exe"
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

$repoRoot = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $repoRoot $Binary
if (-not (Test-Path $exe)) {
    throw "Binary not found: $exe"
}

$tmp = Join-Path $env:TEMP ("oxyn-uia-" + [Guid]::NewGuid().ToString("N").Substring(0, 6))
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:OXYN_USER_DATA_DIR = Join-Path $tmp "ud"
$env:OXYN_CONFIG_PATH = Join-Path $tmp "cfg.toml"

$proc = Start-Process -FilePath $exe -ArgumentList @("--url=oxyn://newtab") -PassThru
try {
    Start-Sleep -Seconds 4
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty,
        $proc.Id
    )
    $win = [System.Windows.Automation.AutomationElement]::RootElement.FindFirst(
        [System.Windows.Automation.TreeScope]::Children,
        $cond
    )
    if ($null -eq $win) {
        throw "Could not find Oxyn top-level UIA window for PID $($proc.Id)"
    }
    Write-Host "Window: $($win.Current.Name) [$($win.Current.ControlType.ProgrammaticName)]"
    $children = $win.FindAll(
        [System.Windows.Automation.TreeScope]::Children,
        [System.Windows.Automation.Condition]::TrueCondition
    )
    Write-Host "Direct UIA child controls: $($children.Count)"
    foreach ($el in $children) {
        $name = $el.Current.Name
        $ct = $el.Current.ControlType.ProgrammaticName
        $kb = $el.Current.IsKeyboardFocusable
        Write-Host ("  - {0,-24} Focusable={1,-5} Name='{2}'" -f $ct, $kb, $name)
    }
} finally {
    Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
    Start-Sleep -Seconds 1
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}

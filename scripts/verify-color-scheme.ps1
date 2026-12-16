<#
.SYNOPSIS
Verifies website prefers-color-scheme sync in Light and Dark modes using a local HTTP page,
and captures Light/Dark screenshots into docs/screenshots/stage6b/.
#>
param(
    [string]$Binary = "target\release\bundle\vela.exe",
    [int]$WaitSeconds = 3
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$captureScript = Join-Path $PSScriptRoot "capture-stage6.ps1"

$port = 43220

$html = @'
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>Oxyn Color Scheme Test</title>
<style>
  :root { color-scheme: light dark; }
  body {
    font-family: 'Segoe UI', system-ui, sans-serif;
    margin: 40px;
    background: #ffffff;
    color: #111111;
  }
  @media (prefers-color-scheme: dark) {
    body { background: #111418; color: #e6edf3; }
  }
  #status { font-size: 36px; font-weight: 700; margin-top: 16px; }
</style>
</head>
<body>
  <h1>prefers-color-scheme verification</h1>
  <div id="status">loading...</div>
  <script>
    function render() {
      const dark = window.matchMedia('(prefers-color-scheme: dark)').matches;
      document.getElementById('status').textContent = 'DARK=' + dark;
    }
    window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', render);
    render();
  </script>
</body>
</html>
'@
$htmlBytes = [System.Text.Encoding]::UTF8.GetBytes($html)

$job = Start-Job -ScriptBlock {
    param($p, $bytes)
    $l = New-Object System.Net.HttpListener
    $l.Prefixes.Add("http://127.0.0.1:$p/")
    $l.Start()
    try {
        for ($i = 0; $i -lt 10; $i++) {
            $ctx = $l.GetContext()
            $ctx.Response.ContentType = "text/html; charset=utf-8"
            $ctx.Response.ContentLength64 = $bytes.Length
            $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
            $ctx.Response.Close()
        }
    } catch {
    } finally {
        $l.Stop()
    }
} -ArgumentList $port, $htmlBytes

Start-Sleep -Milliseconds 300

try {
    & $captureScript -Name "color-test" -Url "http://127.0.0.1:$port/" -Binary $Binary -WaitSeconds $WaitSeconds -OutSubdir "stage6b"
    foreach ($p in @(
        @{ Name = "newtab"; Url = "vela://newtab" },
        @{ Name = "settings"; Url = "vela://settings" },
        @{ Name = "bookmarks"; Url = "vela://bookmarks" },
        @{ Name = "history"; Url = "vela://history" },
        @{ Name = "agent"; Url = "vela://agent" },
        @{ Name = "about"; Url = "vela://about" }
    )) {
        & $captureScript -Name $p.Name -Url $p.Url -Binary $Binary -WaitSeconds $WaitSeconds -OutSubdir "stage6b"
    }
} finally {
    Stop-Job $job -ErrorAction SilentlyContinue | Out-Null
    Remove-Job $job -Force -ErrorAction SilentlyContinue | Out-Null
}

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$sizes = @(16, 24, 32, 48, 64, 256)
$entries = New-Object System.Collections.Generic.List[object]

foreach ($sz in $sizes) {
    $bmp = New-Object System.Drawing.Bitmap($sz, $sz)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.Clear([System.Drawing.Color]::Transparent)

        $pad = [float]($sz * 0.06)
        $w = [float]($sz - 2.0 * $pad)
        $r = [float]($sz * 0.2)
        $d = [float]($r * 2.0)
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $path.AddArc($pad, $pad, $d, $d, 180, 90)
        $path.AddArc($pad + $w - $d, $pad, $d, $d, 270, 90)
        $path.AddArc($pad + $w - $d, $pad + $w - $d, $d, $d, 0, 90)
        $path.AddArc($pad, $pad + $w - $d, $d, $d, 90, 90)
        $path.CloseFigure()

        $bg = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 17, 20, 24))
        $g.FillPath($bg, $path)

        $ringW = [float]([Math]::Max(1.4, $sz * 0.075))
        $ringPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 77, 163, 255), $ringW)
        $rp = [float]($sz * 0.24)
        $g.DrawEllipse($ringPen, $rp, $rp, [float]($sz - 2.0 * $rp), [float]($sz - 2.0 * $rp))

        $diaW = [float]([Math]::Max(1.2, $sz * 0.05))
        $diaPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(255, 45, 212, 191), $diaW)
        $c = [float]($sz * 0.5)
        $dx = [float]($sz * 0.14)
        $dy = [float]($sz * 0.17)
        $p1 = New-Object System.Drawing.PointF($c, ($c - $dy))
        $p2 = New-Object System.Drawing.PointF(($c + $dx), $c)
        $p3 = New-Object System.Drawing.PointF($c, ($c + $dy))
        $p4 = New-Object System.Drawing.PointF(($c - $dx), $c)
        $g.DrawLine($diaPen, $p1, $p2)
        $g.DrawLine($diaPen, $p2, $p3)
        $g.DrawLine($diaPen, $p3, $p4)
        $g.DrawLine($diaPen, $p4, $p1)

        $dotR = [float]([Math]::Max(1.2, $sz * 0.045))
        $dotB = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 230, 237, 243))
        $g.FillEllipse($dotB, ($c - $dotR), ($c - $dotR), ($dotR * 2.0), ($dotR * 2.0))

        $ms = New-Object System.IO.MemoryStream
        $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
        $entries.Add(@{ Size = $sz; Bytes = $ms.ToArray() })
        $ms.Dispose()
        $bg.Dispose(); $ringPen.Dispose(); $diaPen.Dispose(); $dotB.Dispose(); $path.Dispose()
    } finally {
        $g.Dispose()
        $bmp.Dispose()
    }
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$icoPath = Join-Path $repoRoot "assets\branding\oxyn.ico"
$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($out)
$bw.Write([uint16]0)
$bw.Write([uint16]1)
$bw.Write([uint16]$entries.Count)
$offset = [uint32](6 + 16 * $entries.Count)
foreach ($e in $entries) {
    $dim = [byte]0
    if ($e.Size -lt 256) { $dim = [byte]$e.Size }
    $bw.Write($dim)
    $bw.Write($dim)
    $bw.Write([byte]0)
    $bw.Write([byte]0)
    $bw.Write([uint16]1)
    $bw.Write([uint16]32)
    $bw.Write([uint32]$e.Bytes.Length)
    $bw.Write($offset)
    $offset += [uint32]$e.Bytes.Length
}
foreach ($e in $entries) {
    $bw.Write($e.Bytes)
}
[System.IO.File]::WriteAllBytes($icoPath, $out.ToArray())
$bw.Dispose()
$out.Dispose()
Write-Host "Generated $icoPath ($((Get-Item $icoPath).Length) bytes, $($entries.Count) resolutions)"

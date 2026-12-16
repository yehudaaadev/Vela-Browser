$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$repoRoot = Split-Path -Parent $PSScriptRoot
$iconsDir = Join-Path $repoRoot "branding\icons"
$previewDir = Join-Path $repoRoot "branding\preview"
New-Item -ItemType Directory -Force -Path $iconsDir | Out-Null
New-Item -ItemType Directory -Force -Path $previewDir | Out-Null

function Draw-VelaOrbitMark {
    param(
        [System.Drawing.Graphics]$g,
        [float]$ox,
        [float]$oy,
        [float]$sz,
        [System.Drawing.Color]$arcColor,
        [System.Drawing.Color]$nodeColor,
        [bool]$withContainer = $true,
        [bool]$optical16 = $false
    )
    $s = $sz / 64.0
    if ($withContainer) {
        $pad = [float](4.0 * $s)
        $w = [float](56.0 * $s)
        $r = [float](14.0 * $s)
        $d = [float]($r * 2.0)
        $bgPath = New-Object System.Drawing.Drawing2D.GraphicsPath
        $bgPath.AddArc($ox + $pad, $oy + $pad, $d, $d, 180, 90)
        $bgPath.AddArc($ox + $pad + $w - $d, $oy + $pad, $d, $d, 270, 90)
        $bgPath.AddArc($ox + $pad + $w - $d, $oy + $pad + $w - $d, $d, $d, 0, 90)
        $bgPath.AddArc($ox + $pad, $oy + $pad + $w - $d, $d, $d, 90, 90)
        $bgPath.CloseFigure()
        $bgBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 16, 20, 29))
        $g.FillPath($bgBrush, $bgPath)
        $bgBrush.Dispose()
        $bgPath.Dispose()
    }

    $arcPath = New-Object System.Drawing.Drawing2D.GraphicsPath
    if ($optical16) {
        $arcPath.AddBezier(
            [float]($ox + 12.0 * $s), [float]($oy + 27.5 * $s),
            [float]($ox + 15.2 * $s), [float]($oy + 44.2 * $s),
            [float]($ox + 25.0 * $s), [float]($oy + 53.0 * $s),
            [float]($ox + 35.2 * $s), [float]($oy + 50.2 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 35.2 * $s), [float]($oy + 50.2 * $s),
            [float]($ox + 43.8 * $s), [float]($oy + 47.8 * $s),
            [float]($ox + 50.2 * $s), [float]($oy + 36.2 * $s),
            [float]($ox + 53.2 * $s), [float]($oy + 13.5 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 53.2 * $s), [float]($oy + 13.5 * $s),
            [float]($ox + 47.4 * $s), [float]($oy + 31.2 * $s),
            [float]($ox + 40.8 * $s), [float]($oy + 39.8 * $s),
            [float]($ox + 33.8 * $s), [float]($oy + 41.2 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 33.8 * $s), [float]($oy + 41.2 * $s),
            [float]($ox + 26.2 * $s), [float]($oy + 42.8 * $s),
            [float]($ox + 18.6 * $s), [float]($oy + 37.2 * $s),
            [float]($ox + 12.0 * $s), [float]($oy + 27.5 * $s)
        )
    } else {
        $arcPath.AddBezier(
            [float]($ox + 12.5 * $s), [float]($oy + 27.5 * $s),
            [float]($ox + 15.5 * $s), [float]($oy + 43.2 * $s),
            [float]($ox + 25.0 * $s), [float]($oy + 52.0 * $s),
            [float]($ox + 34.8 * $s), [float]($oy + 49.4 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 34.8 * $s), [float]($oy + 49.4 * $s),
            [float]($ox + 43.2 * $s), [float]($oy + 47.2 * $s),
            [float]($ox + 49.8 * $s), [float]($oy + 35.8 * $s),
            [float]($ox + 53.0 * $s), [float]($oy + 13.5 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 53.0 * $s), [float]($oy + 13.5 * $s),
            [float]($ox + 47.6 * $s), [float]($oy + 31.8 * $s),
            [float]($ox + 41.0 * $s), [float]($oy + 40.8 * $s),
            [float]($ox + 33.8 * $s), [float]($oy + 42.4 * $s)
        )
        $arcPath.AddBezier(
            [float]($ox + 33.8 * $s), [float]($oy + 42.4 * $s),
            [float]($ox + 26.2 * $s), [float]($oy + 44.1 * $s),
            [float]($ox + 18.6 * $s), [float]($oy + 37.8 * $s),
            [float]($ox + 12.5 * $s), [float]($oy + 27.5 * $s)
        )
    }
    $arcPath.CloseFigure()
    $arcBrush = New-Object System.Drawing.SolidBrush($arcColor)
    $g.FillPath($arcBrush, $arcPath)
    $arcBrush.Dispose()
    $arcPath.Dispose()

    $nr = if ($optical16) { [float](7.2 * $s) } else { [float](6.2 * $s) }
    $nx = [float]($ox + 21.5 * $s - $nr)
    $ny = [float]($oy + 17.5 * $s - $nr)
    $nodeBrush = New-Object System.Drawing.SolidBrush($nodeColor)
    $g.FillEllipse($nodeBrush, $nx, $ny, [float]($nr * 2.0), [float]($nr * 2.0))
    $nodeBrush.Dispose()
}

$allSizes = @(16, 24, 32, 48, 64, 128, 256, 512)
$icoSizes = @(16, 24, 32, 48, 64, 256)
$entries = New-Object System.Collections.Generic.List[object]

$arcLight = [System.Drawing.Color]::FromArgb(255, 244, 245, 247)
$nodeBlue = [System.Drawing.Color]::FromArgb(255, 100, 140, 255)

foreach ($sz in $allSizes) {
    $bmp = New-Object System.Drawing.Bitmap($sz, $sz)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        Draw-VelaOrbitMark -g $g -ox 0 -oy 0 -sz $sz -arcColor $arcLight -nodeColor $nodeBlue -withContainer $true -optical16 ($sz -le 24)

        $pngName = switch ($sz) {
            16  { "favicon-16.png" }
            32  { "favicon-32.png" }
            48  { "favicon-48.png" }
            128 { "app-icon-128.png" }
            256 { "app-icon-256.png" }
            512 { "app-icon-512.png" }
            default { "" }
        }
        if ($pngName) {
            $bmp.Save((Join-Path $iconsDir $pngName), [System.Drawing.Imaging.ImageFormat]::Png)
        }
        if ($icoSizes -contains $sz) {
            $ms = New-Object System.IO.MemoryStream
            $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
            $entries.Add(@{ Size = $sz; Bytes = $ms.ToArray() })
            $ms.Dispose()
        }
    } finally {
        $g.Dispose()
        $bmp.Dispose()
    }
}

$out = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($out)
$bw.Write([uint16]0)
$bw.Write([uint16]1)
$bw.Write([uint16]$entries.Count)
$offset = [uint32](6 + 16 * $entries.Count)
foreach ($e in $entries) {
    $dim = if ($e.Size -lt 256) { [byte]$e.Size } else { [byte]0 }
    $bw.Write($dim); $bw.Write($dim); $bw.Write([byte]0); $bw.Write([byte]0)
    $bw.Write([uint16]1); $bw.Write([uint16]32)
    $bw.Write([uint32]$e.Bytes.Length); $bw.Write($offset)
    $offset += [uint32]$e.Bytes.Length
}
foreach ($e in $entries) { $bw.Write($e.Bytes) }
$icoBytes = $out.ToArray()
$bw.Dispose(); $out.Dispose()

$icoPath1 = Join-Path $iconsDir "favicon.ico"
$icoPath2 = Join-Path $repoRoot "assets\branding\oxyn.ico"
[System.IO.File]::WriteAllBytes($icoPath1, $icoBytes)
[System.IO.File]::WriteAllBytes($icoPath2, $icoBytes)

# Render brand showcase PNG (960x540)
$scBmp = New-Object System.Drawing.Bitmap(960, 540)
$sg = [System.Drawing.Graphics]::FromImage($scBmp)
try {
    $sg.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $sg.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $sg.Clear([System.Drawing.Color]::FromArgb(255, 244, 245, 247))

    $mid = [System.Drawing.Color]::FromArgb(255, 16, 20, 29)
    $dark = [System.Drawing.Color]::FromArgb(255, 13, 17, 23)
    $wht = [System.Drawing.Color]::FromArgb(255, 244, 245, 247)
    $slate = [System.Drawing.Color]::FromArgb(255, 146, 155, 170)

    # Top-left light card: Horizontal Lockup
    $cardB = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::White)
    $sg.FillRectangle($cardB, 32, 32, 436, 224)
    Draw-VelaOrbitMark -g $sg -ox 88 -oy 104 -sz 80 -arcColor $mid -nodeColor $nodeBlue -withContainer $false
    $wmFont = New-Object System.Drawing.Font("Segoe UI", 42, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $midB = New-Object System.Drawing.SolidBrush($mid)
    $sg.DrawString("vela", $wmFont, $midB, 184, 114)

    # Top-right dark card: White mark + App Icon
    $darkB = New-Object System.Drawing.SolidBrush($mid)
    $sg.FillRectangle($darkB, 492, 32, 436, 224)
    Draw-VelaOrbitMark -g $sg -ox 572 -oy 96 -sz 96 -arcColor $wht -nodeColor $wht -withContainer $false
    Draw-VelaOrbitMark -g $sg -ox 744 -oy 96 -sz 96 -arcColor $wht -nodeColor $nodeBlue -withContainer $true

    # Bottom row: Monochrome Black, Electric Blue, 48px, 32px, 16px
    $sg.FillRectangle($cardB, 32, 284, 896, 224)
    Draw-VelaOrbitMark -g $sg -ox 88 -oy 352 -sz 88 -arcColor $dark -nodeColor $dark -withContainer $false
    Draw-VelaOrbitMark -g $sg -ox 264 -oy 352 -sz 88 -arcColor $nodeBlue -nodeColor $nodeBlue -withContainer $false
    Draw-VelaOrbitMark -g $sg -ox 448 -oy 372 -sz 48 -arcColor $wht -nodeColor $nodeBlue -withContainer $true
    Draw-VelaOrbitMark -g $sg -ox 584 -oy 380 -sz 32 -arcColor $wht -nodeColor $nodeBlue -withContainer $true
    Draw-VelaOrbitMark -g $sg -ox 704 -oy 388 -sz 16 -arcColor $wht -nodeColor $nodeBlue -withContainer $true -optical16 $true

    $capFont = New-Object System.Drawing.Font("Segoe UI", 13, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $slateB = New-Object System.Drawing.SolidBrush($slate)
    $sg.DrawString("Vela Orbit — Primary Lockup, Monochrome, Electric Blue & Optical Favicon Scale (48 / 32 / 16px)", $capFont, $slateB, 88, 468)

    $scBmp.Save((Join-Path $previewDir "logo-showcase.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $cardB.Dispose(); $darkB.Dispose(); $midB.Dispose(); $slateB.Dispose(); $wmFont.Dispose(); $capFont.Dispose()
} finally {
    $sg.Dispose()
    $scBmp.Dispose()
}

Write-Host "Generated Vela Orbit icons + showcase in $iconsDir and $previewDir"

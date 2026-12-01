# Makes the Windows icon files from the RustControll app icon (res/brand/app-icon.png).
# Run from the repo root: pwsh tools/make-icons.ps1
Add-Type -AssemblyName System.Drawing
$src = [System.Drawing.Image]::FromFile((Resolve-Path "res/brand/app-icon.png"))

function Get-SquarePng([int]$size) {
    $bmp = New-Object System.Drawing.Bitmap $size, $size
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $scale = [Math]::Min($size / $src.Width, $size / $src.Height)
    $w = $src.Width * $scale; $h = $src.Height * $scale
    $g.DrawImage($src, ($size - $w) / 2, ($size - $h) / 2, $w, $h)
    $g.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
    return ,$ms.ToArray()
}

function Write-Ico([string]$path, [int[]]$sizes) {
    $images = @($sizes | ForEach-Object { ,(Get-SquarePng $_) })
    $fs = [System.IO.File]::Create($path)
    $bw = New-Object System.IO.BinaryWriter $fs
    $bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$sizes.Count)
    $offset = 6 + 16 * $sizes.Count
    for ($i = 0; $i -lt $sizes.Count; $i++) {
        $s = $sizes[$i]; $b = if ($s -ge 256) { 0 } else { $s }
        $bw.Write([byte]$b); $bw.Write([byte]$b); $bw.Write([byte]0); $bw.Write([byte]0)
        $bw.Write([UInt16]1); $bw.Write([UInt16]32)
        $bw.Write([UInt32]$images[$i].Length); $bw.Write([UInt32]$offset)
        $offset += $images[$i].Length
    }
    foreach ($img in $images) { $bw.Write($img) }
    $bw.Close()
}

Write-Ico "res/icon.ico" @(16, 24, 32, 48, 64, 128, 256)
Write-Ico "res/tray-icon.ico" @(16, 20, 24, 32, 48)
foreach ($s in 32, 64, 128) { [System.IO.File]::WriteAllBytes((Join-Path (Get-Location) "res/${s}x${s}.png"), (Get-SquarePng $s)) }
[System.IO.File]::WriteAllBytes((Join-Path (Get-Location) "res/128x128@2x.png"), (Get-SquarePng 256))
[System.IO.File]::WriteAllBytes((Join-Path (Get-Location) "res/icon.png"), (Get-SquarePng 256))
$src.Dispose()
"Icons written."

# VICE6_2X: puts a session's screenshots on sheets of -Columns x -Rows small pictures, each
# labelled with its time, so many frames can be checked for graphics faults at once.
#   .\scripts\contact-sheet.ps1 -Dir <frames folder> [-Out <folder>] [-Columns 4] [-Rows 4] [-Width 640]
# Writes sheet-01.jpg, sheet-02.jpg, ... in -Out (default: <Dir>\sheets), oldest frames first.
param([Parameter(Mandatory)][string]$Dir, [string]$Out, [int]$Columns = 4, [int]$Rows = 4, [int]$Width = 640, [datetime]$Since = [datetime]::MinValue)
Add-Type -AssemblyName System.Drawing
if (-not $Out) { $Out = Join-Path $Dir 'sheets' }
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$frames = Get-ChildItem -Path $Dir -File | Where-Object { $_.Name -match '^(frame|shot)-.*.(png|jpg)$' -and $_.LastWriteTime -ge $Since -and $_.Length -gt 20000 } | Sort-Object LastWriteTime
$height = [int]($Width * 9 / 16)
$per = $Columns * $Rows
$jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
$quality = New-Object System.Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]85)
$font = New-Object System.Drawing.Font 'Consolas', 14
for ($s = 0; $s * $per -lt $frames.Count; $s++) {
    $sheet = New-Object System.Drawing.Bitmap ($Width * $Columns), ($height * $Rows)
    $g = [System.Drawing.Graphics]::FromImage($sheet)
    $g.InterpolationMode = 'HighQualityBicubic'
    $g.Clear([System.Drawing.Color]::Black)
    $chunk = $frames | Select-Object -Skip ($s * $per) -First $per
    $i = 0
    foreach ($f in $chunk) {
        $img = [System.Drawing.Image]::FromFile($f.FullName)
        $x = ($i % $Columns) * $Width; $y = [Math]::Floor($i / $Columns) * $height
        $g.DrawImage($img, $x, $y, $Width, $height)
        $img.Dispose()
        $label = '{0} {1}' -f $f.LastWriteTime.ToString('HH:mm:ss'), $f.BaseName
        $g.FillRectangle([System.Drawing.Brushes]::Black, $x, $y, 260, 22)
        $g.DrawString($label, $font, [System.Drawing.Brushes]::Yellow, $x + 2, $y + 1)
        $i++
    }
    $g.Dispose()
    $path = Join-Path $Out ('sheet-{0:D2}.jpg' -f ($s + 1))
    $sheet.Save($path, $jpeg, $quality)
    $sheet.Dispose()
    $path
}

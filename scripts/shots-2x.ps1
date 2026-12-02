# VICE6_2X: screenshots of the screen every -Every seconds while vice6.exe runs, so graphics
# faults can be looked at after a session. Works with the release build (a desktop copy from this
# process, about 50 ms, nothing in the title). Files: shot-<HHmmss>-<fps>fps.jpg, the fps read
# from the title's window title. Waits up to -WaitStart s for vice6.exe, stops when it exits,
# keeps the newest -Keep pictures.
#   .\scripts\shots-2x.ps1 -Dir <folder> [-Session] [-Every 10] [-Keep 500] [-Width 1920]
# -Attach: also a vice6.exe already running. -Session: the pictures go in a new <Dir>\<yyyyMMdd-HHmmss> folder.
param([Parameter(Mandatory)][string]$Dir, [switch]$Session, [switch]$Attach, [int]$Every = 10, [int]$Keep = 500, [int]$WaitStart = 600, [int]$Width = 1920)
$ErrorActionPreference = 'SilentlyContinue'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -Namespace V2X -Name Dpi -MemberDefinition '[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();'
[V2X.Dpi]::SetProcessDPIAware() | Out-Null
if ($Session) { $Dir = Join-Path $Dir (Get-Date -Format 'yyyyMMdd-HHmmss') }
New-Item -ItemType Directory -Force -Path $Dir | Out-Null
$jpeg = [System.Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' }
$quality = New-Object System.Drawing.Imaging.EncoderParameters 1
$quality.Param[0] = New-Object System.Drawing.Imaging.EncoderParameter ([System.Drawing.Imaging.Encoder]::Quality, [long]90)
$t0 = Get-Date
$game = $null
while (-not $game -and ((Get-Date) - $t0).TotalSeconds -lt $WaitStart) {
    $game = Get-Process -Name vice6 | Where-Object { $Attach -or $_.StartTime -ge $t0.AddSeconds(-60) } | Select-Object -First 1
    if (-not $game) { Start-Sleep -Seconds 2 }
}
if (-not $game) { exit 1 }
while (-not $game.HasExited) {
    Start-Sleep -Seconds $Every
    $game.Refresh()
    if ($game.HasExited) { break }
    $fps = if ($game.MainWindowTitle -match '([\d.]+) fps') { $matches[1] } else { 'na' }
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $full = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
    $g = [System.Drawing.Graphics]::FromImage($full)
    $g.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $g.Dispose()
    $h = [int]($Width * $screen.Height / $screen.Width)
    $small = New-Object System.Drawing.Bitmap $full, $Width, $h
    $full.Dispose()
    $small.Save((Join-Path $Dir ('shot-{0}-{1}fps.jpg' -f (Get-Date -Format 'HHmmss'), $fps)), $jpeg, $quality)
    $small.Dispose()
    $pictures = Get-ChildItem -Path $Dir -Filter 'shot-*.jpg' | Sort-Object LastWriteTime
    if ($pictures.Count -gt $Keep) { $pictures | Select-Object -First ($pictures.Count - $Keep) | Remove-Item -Force }
}

# Starts the title with the settings this fork is played with (README.md, "How to run it").
# It runs as the Series S, at 1280x720.
#   scripts\play.ps1 -Exe <path of your own copy's executable>
# -Safe         without the newer, faster ways (the first thing to try when something is wrong)
# -RayTracing   the title's own ray-traced indirect light: lit interiors, about a third slower
# -Build        target\diag (the default, the build all measurements are of) or target\release
# -More         other settings: -More @{VICE6_PANEL='1'}
# Device-removed data keeps page faults only (VICE6_D3D12_DRED=faults): the runtime's breadcrumbs
# after every command (=light) cost an RTX 2080 Ti about 37 ms of card time a frame. For a device
# loss: -More @{VICE6_D3D12_DRED='light'}
# Run it from a normal window, not as administrator: the driver then keeps its shader cache elsewhere.
# These are the settings docs\findings.md was measured with. scripts\play-nvidia.ps1 and vice6.exe play set
# more since (the heaps' records at the submit, write-combined copies left on the card, the texture pool's): to
# compare with those, pass them with -More.
param(
    [Parameter(Mandatory)][string]$Exe,
    [switch]$Safe,
    [switch]$RayTracing,
    [ValidateSet('diag', 'release')][string]$Build = 'diag',
    [hashtable]$More = @{}
)
$settings = @{
    VICE6_TEXTURE_NO_WAIT = '1'; VICE6_RELAY = '2'; VICE6_WIDE_BACK = '1'; VICE6_CARD_REHASH_RUNS = '1'
    VICE6_JOIN_COPIES = '1'; VICE6_INDIRECT_WINDOW = '1'; VICE6_RELAY_COPY = '1'; VICE6_CARD_STEPS = '2'
    VICE6_INDIRECT_BATCH = '2'; VICE6_MAP_THREADS = '1'; VICE6_TITLE_PRIORITIES = '0'; VICE6_CARD_AWAKE = '0'
    VICE6_SHOW_AFTER = '1'; VICE6_AMBIENT = '0.8'; VICE6_D3D12_DRED = 'faults'; VICE6_SKIP_PIPELINES = 'none'
    VICE6_DISPLAY_MODE = '1280x720'
}
if ($Safe) {
    $settings.VICE6_UNDER_WIDE = '0'; $settings.VICE6_LAND_ECHO = '0'
} else {
    $settings.VICE6_THIN = '1'; $settings.VICE6_JOIN_PARTS = '8'; $settings.VICE6_UPLOAD_AHEAD = '1'
}
if ($RayTracing) { $settings.VICE6_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }

$vice6 = Join-Path $PSScriptRoot "..\target\$Build\vice6.exe"
if (-not (Test-Path $vice6)) { Write-Host "No $vice6. Build it first (README.md)."; exit 1 }
if (-not (Test-Path $Exe)) { Write-Host "No $Exe."; exit 1 }
# (Other settings left over in this window go; where your files are, and which card, stay: the launcher's KEPT,
# apps\vice6\src\play.rs. Without VICE6_HOME here the files went to %LOCALAPPDATA%, #751.)
$paths = 'VICE6_MENU_PAD', 'VICE6_HOME', 'VICE6_ADAPTER', 'VICE6_CONFIG', 'VICE6_GAME_DIR', 'VICE6_CACHE_DIR', 'VICE6_DATA_DIR', 'VICE6_STREAMLINE_DIR', 'VICE6_FIDELITYFX_DIR', 'VICE6_LOG'
Get-ChildItem Env:VICE6_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
foreach ($k in $settings.Keys) { Set-Item "Env:$k" $settings[$k] }
$Exe = (Resolve-Path $Exe).Path
Push-Location (Join-Path $PSScriptRoot '..')   # vice6.toml is looked for here
try { & $vice6 run $Exe --console series-s --execute } finally { Pop-Location }
exit $LASTEXITCODE

# VICE6_2X: bench.ps1 in the 2X home (%LOCALAPPDATA%\vice6-2x), 4K, DLSS Quality, no frame generation.
#   .\scripts\bench-2x.ps1 -Label ab-send -Ab 'VICE6_SEND_INDEX'
#   .\scripts\bench-2x.ps1 -Label base -FirstBoot
# -Ab names up to 8 switches that VICE6_AB turns on and off every -AbSeconds in the same run.
# -Set adds switches (NAME=VALUE;NAME=VALUE). Per-pipeline card time is on (VICE6_CARD_METER_PIPELINES=1).
param(
    [string]$Label = 'run',
    [string]$Ab = '',
    [int]$AbSeconds = 20,
    [string]$Set = '',
    [int]$Seconds = 300,
    [int]$Warmup = 30,
    [switch]$FirstBoot,
    [string]$Seed = '',
    [ValidateSet('1440', '4k')][string]$Res = '4k'
)
$ErrorActionPreference = 'Stop'
$env:VICE6_HOME = Join-Path $env:LOCALAPPDATA 'vice6-2x'
$switches = @{ VICE6_CARD_METER_PIPELINES = '1'; VICE6_LIBRARY_STATIC_SAMPLERS = '0' }
if ($Ab) { $switches.VICE6_AB = "$AbSeconds,$Ab" }
foreach ($pair in ($Set -split ';' | Where-Object { $_ })) {
    $name, $value = $pair -split '=', 2
    $switches[$name.Trim()] = $value.Trim()
}
$args2 = @{ Label = $Label; Switches = $switches; Seconds = $Seconds; Warmup = $Warmup; Res = $Res; Dlss = 'quality'; FrameGen = 'off'; AllowMenuFile = $true }
if ($FirstBoot) { $args2.FirstBoot = $true }
if ($Seed) { $args2.Seed = $Seed }
& (Join-Path $PSScriptRoot 'bench.ps1') @args2

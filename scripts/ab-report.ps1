# VICE6_2X: per A/B state (VICE6_AB) of a run's log, the frame lines' preparing and copies per 1000 draws.
#   .\scripts\ab-report.ps1 -Log <vice6.log> [-MinDraws 1500]
# Copies the log first (never reads a live log in place: a bench reading it fails).
param([Parameter(Mandatory)][string]$Log, [int]$MinDraws = 1500)
$tmp = Join-Path $env:TEMP ('ab-report-{0}.log' -f [guid]::NewGuid())
Copy-Item -LiteralPath $Log -Destination $tmp -Force
$esc = [char]27
$phases = New-Object System.Collections.Generic.List[object]
$frames = New-Object System.Collections.Generic.List[object]
$reFrame = [regex]'^(\S+)\s+INFO vice6_gpu::host: ([\d.]+) fps, ([\d.]+) ms/frame \(([\d.]+) preparing: copies ([\d.]+) ms ([\d.]+) MB, textures ([\d.]+) ms [\d.]+ MB; ([\d.]+) on the GPU; ([\d.]+) copying back [\d.]+ MB\), (\d+) draws/frame'
$rePhase = [regex]'^(\S+)\s+INFO vice6_gpu::ab: A/B phase (\d+) bits (\d+) on \[([^\]]*)\]'
foreach ($raw in [IO.File]::ReadLines($tmp)) {
    $line = $raw -replace "$esc\[[0-9;]*m", ''
    $m = $rePhase.Match($line)
    if ($m.Success) { $phases.Add([pscustomobject]@{ End = [datetime]::Parse($m.Groups[1].Value); Bits = [int]$m.Groups[3].Value; Names = $m.Groups[4].Value }); continue }
    $m = $reFrame.Match($line)
    if ($m.Success) {
        $frames.Add([pscustomobject]@{ At = [datetime]::Parse($m.Groups[1].Value); Fps = [double]$m.Groups[2].Value; Prep = [double]$m.Groups[4].Value; Copies = [double]$m.Groups[5].Value; Mb = [double]$m.Groups[6].Value; Gpu = [double]$m.Groups[8].Value; Back = [double]$m.Groups[9].Value; Draws = [int]$m.Groups[10].Value })
    }
}
Remove-Item $tmp -Force
"phases $($phases.Count), frame lines $($frames.Count)"
$rows = foreach ($f in $frames) {
    if ($f.Draws -lt $MinDraws) { continue }
    # The phase the 5-second line falls in, whole: its end after the line, the previous end at least 6 s before.
    $i = 0; while ($i -lt $phases.Count -and $phases[$i].End -lt $f.At) { $i++ }
    if ($i -eq 0 -or $i -ge $phases.Count) { continue }
    if (($f.At - $phases[$i - 1].End).TotalSeconds -lt 6) { continue }
    $f | Add-Member -NotePropertyName Bits -NotePropertyValue $phases[$i].Bits -PassThru | Add-Member -NotePropertyName Names -NotePropertyValue $phases[$i].Names -PassThru
}
$rows | Group-Object Bits | Sort-Object { [int]$_.Name } | ForEach-Object {
    $g = $_.Group
    $per = { param($k) [Math]::Round((($g | ForEach-Object { $_.$k / ($_.Draws / 1000) }) | Measure-Object -Average).Average, 2) }
    [pscustomobject]@{
        Bits = $_.Name; On = $g[0].Names; Lines = $g.Count
        Draws = [int]($g | Measure-Object Draws -Average).Average
        Fps = [Math]::Round(($g | Measure-Object Fps -Average).Average, 1)
        PrepPer1k = & $per 'Prep'; CopiesPer1k = & $per 'Copies'; MbPer1k = & $per 'Mb'; GpuPer1k = & $per 'Gpu'
    }
} | Format-Table -AutoSize

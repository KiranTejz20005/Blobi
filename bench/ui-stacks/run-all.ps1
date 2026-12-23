<#  Runs candidates round-robin through one fixed timeline and appends one JSON
    line per run to results\runs.jsonl. A run whose CPU windows overlapped a
    compiler is kept but flagged, and repeated (up to -Retries extra passes).
    Kinds: main (memory, CPU, pacing), gpu (separate run: the counters cost
    CPU), latency (five opens from rest), pace (short animation run) and idle
    (15 s settle + 30 s CPU), which fit between other jobs' compiles, and mem
    (the main timeline without the CPU windows; does not wait for quiet).
    .\run-all.ps1 -Only d2d-hw,d2d-soft -Runs 3 #>
param([string[]]$Only, [int]$Runs = 3, [int]$Retries = 2, [int]$CalmTries = 15, [string[]]$Kinds = @('main', 'gpu', 'latency'), [string]$Out = "$PSScriptRoot\results")
$ErrorActionPreference = 'Stop'
$all = [ordered]@{
  'd2d-hw'          = 'ui-d2d', ''
  'd2d-hw-slim'     = 'ui-d2d', '--slim'
  'd2d-warp'        = 'ui-d2d', '--warp'
  'd2d-soft'        = 'ui-d2d', '--soft'
  'd2d-hw-hybrid'   = 'ui-d2d', '--hybrid'
  'd2d-warp-hybrid' = 'ui-d2d', '--warp --hybrid'
  'tinyskia'        = 'ui-tinyskia', ''
  'wgpu-dx12'       = 'ui-wgpu', ''
  'egui-glow'       = 'ui-egui', ''
  'slint-sw-ulw'    = 'ui-slint', ''
  'slint-winit-sw'  = 'ui-slint', '--winit-sw'
  'slint-winit-gl'  = 'ui-slint', '--winit-gl'
}
# The two OpenGL candidates never showed correct output (see the report), so
# they only run when named with -Only.
if (-not $Only) { $Only = @($all.Keys | Where-Object { $_ -notin 'egui-glow', 'slint-winit-gl' }) }
$null = New-Item -ItemType Directory -Force $Out
$Out = (Resolve-Path $Out).Path      # the candidates run from another directory
$log = Join-Path $Out 'runs.jsonl'
$measure = Join-Path (Split-Path $PSScriptRoot) 'measure.ps1'
#                 0-47 closed | 47-61 anim | 61-70 open | 70-92 closed again
$plan = @{
  main    = @{ t = 'closed:47,anim:14,open:9,closed:22'; s = 'idle:15:30,anim:49:10,open:65:4,idleAfterUse:86:4' }
  gpu     = @{ t = 'closed:12,anim:12,closed:12'; s = 'idle:6:4,anim:14:8,idleAfterUse:32:3' }
  mem     = @{ t = 'closed:17,anim:6,open:5,closed:19'; s = 'idle:15:0,anim:20:0,open:26:0,idleAfterUse:45:0' }
  pace    = @{ t = 'closed:4,anim:13,closed:1'; s = 'idle:1:2,anim:5.5:10' }
  idle    = @{ t = 'closed:47'; s = 'idle:15:30' }
  latency = @{ t = 'closed:4,open:2,closed:5,open:2,closed:5,open:2,closed:5,open:2,closed:5,open:2,closed:1'; s = 'x:2.5:1' }
}
# Background load limit, percent of one core (this CPU has 1200). Covers what
# the compiler check cannot name, e.g. an antivirus scan of new binaries.
$busyLimit = 300
function Wait-Calm {
  for ($i = 0; $i -lt $CalmTries; $i++) {
    $v = 12 * (Get-Counter '\Processor(_Total)\% Processor Time' -SampleInterval 4).CounterSamples[0].CookedValue
    if ($v -lt $busyLimit * 0.8 -and -not (Get-Process cargo, rustc, ffmpeg -ErrorAction SilentlyContinue)) { return }
  }
  Write-Host "still $([int]$v)% busy: measuring anyway, the run will be flagged"
}
# DWM composes at the panel rate only while the monitor is awake; asleep it was
# about 60 Hz here. Every run records the rate it really ran against.
Add-Type -Namespace BlobiBench -Name Dwm -MemberDefinition '[DllImport("dwmapi.dll")] public static extern int DwmFlush();'
function Get-DwmHz {
  $null = [BlobiBench.Dwm]::DwmFlush(); $w = [Diagnostics.Stopwatch]::StartNew()
  for ($i = 0; $i -lt 60; $i++) { $null = [BlobiBench.Dwm]::DwmFlush() }
  60 / $w.Elapsed.TotalSeconds
}
function Invoke-One([string]$name, [string]$kind) {
  $exe, $flags = $all[$name]
  $tmp = Join-Path $Out "tmp-$PID"
  $p = $plan[$kind]
  # Memory and open latency are wanted whatever the load (and keep the flag).
  $quiet = $kind -notin 'mem', 'latency'
  if ($quiet) { Wait-Calm }
  $hz = Get-DwmHz
  $mp = @{
    ExePath = "$PSScriptRoot\target\release\$exe.exe"; Schedule = $p.s; Json = "$tmp-m.json"; WaitQuiet = $quiet; KeepRunning = $true
    ExeArgs = "--timeline $($p.t) --refresh-ms $([math]::Round(1000 / $hz, 3)) --stats `"$tmp-s.json`" $flags"; Gpu = ($kind -eq 'gpu')
  }
  Remove-Item "$tmp-*.json" -ErrorAction SilentlyContinue
  & $measure @mp
  $m = Get-Content "$tmp-m.json" -Raw | ConvertFrom-Json
  $proc = Get-Process -Id $m.pid -ErrorAction SilentlyContinue
  if ($proc -and -not $proc.WaitForExit(60000)) { Stop-Process -Id $m.pid -Force; throw "$name did not exit" }
  $s = Get-Content "$tmp-s.json" -Raw | ConvertFrom-Json
  Remove-Item "$tmp-*.json"
  $bad = @($m.phases.PSObject.Properties | Where-Object { $_.Value.contended -or $_.Value.restOfSystemCpuPct -gt $busyLimit }).Count -gt 0 -or @(Get-Process cargo, rustc -ErrorAction SilentlyContinue).Count -gt 0
  $line = [ordered]@{ name = $name; kind = $kind; contended = $bad; dwmHz = $hz; when = $m.when; exeMB = $m.exeMB; phases = $m.phases; stats = $s } | ConvertTo-Json -Depth 8 -Compress
  [IO.File]::AppendAllText($log, $line + "`n")
  '{0} {1,-16} {2,-7} idle priv {3:n1} MB, first frame {4:n0} ms, {5:n1} fps of {6:n0} Hz{7}' -f (Get-Date -Format T), $name, $kind, $m.phases.PSObject.Properties.Value[0].privateWsMB, $s.first_frame_ms, $s.fps, $hz, $(if ($bad) { ' CONTENDED' }) | Write-Host
  -not $bad
}
foreach ($kind in $Kinds) {
  $todo = @(for ($i = 0; $i -lt $(if ($kind -eq 'gpu') { 1 } else { $Runs }); $i++) { $Only })
  for ($pass = 0; $pass -le $Retries -and $todo; $pass++) {
    $todo = @(foreach ($n in $todo) { if (-not (Invoke-One $n $kind | Select-Object -Last 1)) { $n } })
  }
}
